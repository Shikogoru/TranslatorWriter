use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;

use tw_core::{
    CandidateSet, CandidatesView, Command, Effect, Epoch, Mode, Session, Settings, StatusMessage,
    TranslateError, TranslationRequest,
};

use crate::bar_paint::cjk_context_for_lang;
use crate::candidate_bar::{CandidateBar, WM_BAR_COMMIT, WM_BAR_DISMISS};
use crate::ffi::{
    apply_window_icon, clear_handler, client_rect, client_to_screen, create_window, destroy_icon,
    enable_dpi_awareness, install_handler, invalidate_rect, kill_timer, monitor_work_area,
    post_quit, register_window_class, run_message_loop, screen_dc, set_timer,
    set_topmost as ffi_set_topmost, set_window_text, show_and_focus, show_info_box,
    unregister_hotkey, window_dpi, Hmenu, Hwnd, Rect, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_HOTKEY, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION,
    WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE,
    WM_PAINT, WM_SETFOCUS, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_TIMER,
};
use crate::file::{
    format_title, handle_close_action, load_initial_file, open_file_action, run_startup_recovery,
    save_file_action, AppHooks,
};
use crate::font::{FontAvailability, FontSet, GdiMeasurer};
use crate::input::{
    self, build_language_menu, handle_menu_command, setup_hotkey, LatencyTracker, HOTKEY_ID,
};
use crate::render::{
    caret_client_rect, clamp_scroll, ensure_caret_visible, paint, CARET_BLINK_MS, CARET_TIMER_ID,
};
use crate::text_layout::{layout_text, Layout};

const WINDOW_CLASS: &str = "TranslatorWriterWindow";
const DEADLINE_TIMER_ID: usize = 2;
const POLL_TIMER_ID: usize = 3;
const POLL_INTERVAL_MS: u32 = 30;
const AUTOSAVE_TIMER_ID: usize = 4;
const AUTOSAVE_INTERVAL_MS: u32 = 30_000;

pub trait TranslationWorker {
    fn send(&mut self, req: TranslationRequest) -> bool;
    fn try_recv(&mut self) -> Result<(Epoch, Result<CandidateSet, TranslateError>), TryRecvError>;
}

pub struct RunConfig {
    pub initial_file: Option<PathBuf>,
    pub settings: Settings,
    pub font_pt: u32,
    pub always_on_top: bool,
    pub hotkey: Option<(u32, u32)>,
    pub hotkey_label: String,
    pub worker: Option<Box<dyn TranslationWorker>>,
    pub startup_error: Option<String>,
    pub hooks: Option<Box<dyn AppHooks>>,
}

pub fn set_topmost(hwnd: Hwnd, on: bool) {
    ffi_set_topmost(hwnd, on);
}

pub struct WindowState {
    pub session: Session,
    pub file_path: Option<PathBuf>,
    pub dirty: bool,
    pub layout: Layout,
    pub layout_dirty: bool,
    pub fonts: FontSet,
    pub font_pt: u32,
    pub availability: FontAvailability,
    pub tab_width: i32,
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub caret_visible: bool,
    pub drag_anchor: Option<usize>,
    pub pending_high_surrogate: Option<u16>,
    pub bar: CandidateBar,
    pub worker: Option<Box<dyn TranslationWorker>>,
    pub in_flight: usize,
    pub latest_sent_epoch: Option<Epoch>,
    pub poll_active: bool,
    pub pending_deadline_epoch: Option<Epoch>,
    pub ime_composing: bool,
    pub menu: Option<Hmenu>,
    pub hotkey_registered: bool,
    pub hooks: Option<Box<dyn AppHooks>>,
    pub(crate) latency: LatencyTracker,
}

impl WindowState {
    pub fn ensure_layout(&mut self) -> bool {
        if !self.layout_dirty {
            return false;
        }
        let Ok(dc) = screen_dc() else {
            return false;
        };
        let ctx = cjk_context_for_lang(self.session.pair().target);
        let text = self.session.document().text();
        let mut title_changed = false;
        if self.fonts.ensure_roles_for_text(&dc, text, ctx) {
            let prev_missing = self.availability.any_missing();
            self.availability = self.fonts.validate();
            title_changed = self.availability.any_missing() != prev_missing;
        }
        let measurer = GdiMeasurer {
            dc: &dc,
            fonts: &self.fonts,
            tab_width: self.tab_width,
        };
        self.layout = layout_text(text, &measurer, ctx);
        self.layout_dirty = false;
        title_changed
    }

    pub fn update_title(&self, hwnd: Hwnd) {
        let title = format_title(
            self.file_path.as_deref(),
            self.dirty,
            self.availability.any_missing(),
        );
        set_window_text(hwnd, &title);
    }

    pub fn mark_dirty(&mut self, hwnd: Hwnd) {
        if !self.dirty {
            self.dirty = true;
            self.update_title(hwnd);
        }
    }

    fn caret_screen_and_work(&self, hwnd: Hwnd) -> (Rect, Rect) {
        let client_caret = caret_client_rect(
            &self.layout,
            self.session.document().caret(),
            self.fonts.dpi(),
            self.scroll_x,
            self.scroll_y,
        );
        let screen_caret = client_to_screen(hwnd, client_caret);
        let work = monitor_work_area(hwnd, screen_caret.left, screen_caret.top);
        (screen_caret, work)
    }

    pub(crate) fn cancel_deadline_timer(&mut self, hwnd: Hwnd) {
        if self.pending_deadline_epoch.take().is_some() {
            kill_timer(hwnd, DEADLINE_TIMER_ID);
        }
    }

    pub fn apply_effects(&mut self, hwnd: Hwnd, effects: &[Effect]) {
        let mut need_redraw = false;
        let mut need_scroll = false;
        let mut need_invalidate = false;
        let mut caret_moved = false;
        let mut pending_show: Option<CandidatesView> = None;
        let mut pending_hide = false;
        let mut pending_error: Option<String> = None;

        for effect in effects {
            match effect {
                Effect::Redraw { caret_moved: moved } => {
                    self.layout_dirty = true;
                    need_redraw = true;
                    if *moved {
                        caret_moved = true;
                    }
                }
                Effect::ScrollCaretIntoView => need_scroll = true,
                Effect::ShowCandidates(view) => {
                    pending_show = Some(view.clone());
                    pending_hide = false;
                    pending_error = None;
                }
                Effect::HideCandidates => {
                    pending_show = None;
                    pending_error = None;
                    pending_hide = true;
                    need_invalidate = true;
                }
                Effect::Status(StatusMessage::Error(err)) => {
                    pending_show = None;
                    pending_hide = false;
                    pending_error = Some(err.to_string());
                }
                Effect::Deadline { epoch, after_ms } => {
                    self.pending_deadline_epoch = Some(*epoch);
                    set_timer(hwnd, DEADLINE_TIMER_ID, (*after_ms).max(1));
                }
                Effect::Translate(req) => {
                    if let Some(worker) = self.worker.as_mut() {
                        if worker.send(req.clone()) {
                            self.in_flight += 1;
                            self.latest_sent_epoch = Some(req.epoch);
                            if !self.poll_active {
                                set_timer(hwnd, POLL_TIMER_ID, POLL_INTERVAL_MS);
                                self.poll_active = true;
                            }
                        }
                    }
                }
                Effect::Cancel(ep) => {
                    if self.pending_deadline_epoch == Some(*ep) {
                        self.cancel_deadline_timer(hwnd);
                    }
                }
                Effect::Status(_) => {}
            }
        }

        if need_redraw || need_scroll {
            if self.ensure_layout() {
                self.update_title(hwnd);
            }
            self.caret_visible = true;
        }
        if need_scroll {
            let rc = client_rect(hwnd);
            ensure_caret_visible(
                &self.layout,
                self.session.document().caret(),
                rc.right - rc.left,
                rc.bottom - rc.top,
                self.fonts.dpi(),
                &mut self.scroll_x,
                &mut self.scroll_y,
            );
        }
        if need_redraw || need_scroll || need_invalidate {
            invalidate_rect(hwnd, None);
        }

        if self.session.mode() == Mode::Off {
            self.cancel_deadline_timer(hwnd);
            self.bar.hide();
            return;
        }

        let target = self.session.pair().target;
        if let Some(view) = pending_show {
            if !self.ime_composing {
                let (caret_screen, work) = self.caret_screen_and_work(hwnd);
                self.bar.show(&view, target, caret_screen, work);
            }
        } else if let Some(err_msg) = pending_error {
            if !self.ime_composing {
                let (caret_screen, work) = self.caret_screen_and_work(hwnd);
                self.bar.show_error(&err_msg, target, caret_screen, work);
            }
        } else if pending_hide || caret_moved {
            self.bar.hide();
        }
    }

    pub fn open_file(&mut self, hwnd: Hwnd) {
        open_file_action(self, hwnd);
    }

    pub fn save_file(&mut self, hwnd: Hwnd) -> bool {
        save_file_action(self, hwnd)
    }

    pub(crate) fn autosave_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        let text = self.session.document().text();
        let path = self.file_path.as_deref();
        if let Some(hooks) = self.hooks.as_mut() {
            hooks.on_autosave(path, text);
        }
    }
}

pub fn run(mut cfg: RunConfig) -> Result<(), String> {
    enable_dpi_awareness();
    register_window_class(WINDOW_CLASS)
        .map_err(|code| format!("RegisterClassW thất bại (mã lỗi {code})"))?;

    let hwnd = create_window(WINDOW_CLASS, "TranslatorInput", 900, 640)
        .map_err(|code| format!("CreateWindowExW thất bại (mã lỗi {code})"))?;
    let icons = apply_window_icon(hwnd);
    if cfg.always_on_top {
        set_topmost(hwnd, true);
    }

    let dpi = window_dpi(hwnd);
    let fonts = FontSet::new(dpi, cfg.font_pt)
        .map_err(|code| format!("CreateFontW/GDI thất bại (mã lỗi {code})"))?;
    let availability = fonts.validate();
    let dc = screen_dc().map_err(|code| format!("GetDC thất bại (mã lỗi {code})"))?;
    let tab_width = fonts.space_width(&dc) * 4;

    let mut session = Session::new(cfg.settings);
    let file_path = load_initial_file(hwnd, cfg.initial_file.take(), &mut session);
    let menu = build_language_menu(hwnd, session.pair());
    let (hotkey_registered, hotkey_notice) = cfg.hotkey.map_or((false, None), |hk| {
        setup_hotkey(hwnd, hk, &cfg.hotkey_label)
    });

    let mut state = WindowState {
        session,
        file_path,
        dirty: false,
        layout: Layout::default(),
        layout_dirty: true,
        fonts,
        font_pt: cfg.font_pt,
        availability,
        tab_width,
        scroll_x: 0,
        scroll_y: 0,
        caret_visible: true,
        drag_anchor: None,
        pending_high_surrogate: None,
        bar: CandidateBar::new(hwnd, dpi, cfg.font_pt.saturating_sub(1).max(10)),
        worker: cfg.worker.take(),
        in_flight: 0,
        latest_sent_epoch: None,
        poll_active: false,
        pending_deadline_epoch: None,
        ime_composing: false,
        menu,
        hotkey_registered,
        hooks: cfg.hooks.take(),
        latency: LatencyTracker::new(),
    };
    state.ensure_layout();
    state.update_title(hwnd);

    let startup_err = cfg.startup_error.take();
    let shared = Rc::new(RefCell::new(state));
    let handler_state = Rc::clone(&shared);
    install_handler(Box::new(move |win, msg, w_param, l_param| {
        dispatch_message(&handler_state, win, msg, w_param, l_param)
    }));

    set_timer(hwnd, CARET_TIMER_ID, CARET_BLINK_MS);
    set_timer(hwnd, AUTOSAVE_TIMER_ID, AUTOSAVE_INTERVAL_MS);
    show_and_focus(hwnd);
    run_startup_recovery(&shared, hwnd);
    if let Some(err) = startup_err {
        let mut st = shared.borrow_mut();
        let (caret_screen, work) = st.caret_screen_and_work(hwnd);
        let target = st.session.pair().target;
        st.bar.show_error(&err, target, caret_screen, work);
    }
    if let Some(msg) = hotkey_notice {
        show_info_box(hwnd, "TranslatorInput", &msg);
    }

    run_message_loop();
    clear_handler();
    destroy_icon(icons.0);
    destroy_icon(icons.1);
    Ok(())
}

fn poll_worker(state: &mut WindowState, hwnd: Hwnd) {
    let mut completed = Vec::new();
    let mut disconnected = false;
    if let Some(worker) = state.worker.as_mut() {
        loop {
            match worker.try_recv() {
                Ok(item) => completed.push(item),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
    }
    if disconnected {
        state.in_flight = 0;
        state.latest_sent_epoch = None;
    }
    for (ep, res) in completed {
        state.in_flight = state.in_flight.saturating_sub(1);
        // Worker xả hàng đợi về request mới nhất nên kết quả khớp lượt cuối khép luôn vòng poll.
        if state.latest_sent_epoch == Some(ep) {
            state.in_flight = 0;
            state.latest_sent_epoch = None;
        }
        let effects = state.session.on_translation(ep, res);
        state.apply_effects(hwnd, &effects);
    }
    if state.in_flight == 0 && state.poll_active {
        kill_timer(hwnd, POLL_TIMER_ID);
        state.poll_active = false;
    }
}

fn dispatch_message(
    shared: &Rc<RefCell<WindowState>>,
    hwnd: Hwnd,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> Option<isize> {
    let Ok(mut state) = shared.try_borrow_mut() else {
        return None;
    };
    match msg {
        WM_ERASEBKGND => Some(1),
        WM_PAINT => {
            if state.ensure_layout() {
                state.update_title(hwnd);
            }
            let doc = state.session.document();
            paint(
                hwnd,
                doc,
                &state.layout,
                &state.fonts,
                state.tab_width,
                state.scroll_x,
                state.scroll_y,
                state.caret_visible,
            );
            Some(0)
        }
        WM_SIZE => {
            if state.ensure_layout() {
                state.update_title(hwnd);
            }
            let rc = client_rect(hwnd);
            let s = &mut *state;
            clamp_scroll(
                &s.layout,
                rc.right - rc.left,
                rc.bottom - rc.top,
                &mut s.scroll_x,
                &mut s.scroll_y,
            );
            invalidate_rect(hwnd, None);
            Some(0)
        }
        WM_DPICHANGED => {
            state.bar.hide();
            let new_dpi = window_dpi(hwnd);
            let font_pt = state.font_pt;
            if let Ok(new_fonts) = FontSet::new(new_dpi, font_pt) {
                state.availability = new_fonts.validate();
                if let Ok(dc) = screen_dc() {
                    state.tab_width = new_fonts.space_width(&dc) * 4;
                }
                state.fonts = new_fonts;
                state
                    .bar
                    .set_dpi(new_dpi, font_pt.saturating_sub(1).max(10));
                state.layout_dirty = true;
                state.ensure_layout();
                state.update_title(hwnd);
                invalidate_rect(hwnd, None);
            }
            Some(0)
        }
        WM_TIMER => match w_param {
            CARET_TIMER_ID => {
                state.caret_visible = !state.caret_visible;
                if state.ensure_layout() {
                    state.update_title(hwnd);
                }
                let caret_rc = caret_client_rect(
                    &state.layout,
                    state.session.document().caret(),
                    state.fonts.dpi(),
                    state.scroll_x,
                    state.scroll_y,
                );
                invalidate_rect(hwnd, Some(&caret_rc));
                Some(0)
            }
            DEADLINE_TIMER_ID => {
                kill_timer(hwnd, DEADLINE_TIMER_ID);
                if let Some(ep) = state.pending_deadline_epoch.take() {
                    let effects = state.session.on_deadline(ep);
                    state.apply_effects(hwnd, &effects);
                }
                Some(0)
            }
            POLL_TIMER_ID => {
                poll_worker(&mut state, hwnd);
                Some(0)
            }
            AUTOSAVE_TIMER_ID => {
                state.autosave_if_dirty();
                Some(0)
            }
            _ => None,
        },
        WM_HOTKEY if w_param == HOTKEY_ID as usize => {
            let effects = state.session.on_toggle_mode();
            state.apply_effects(hwnd, &effects);
            invalidate_rect(hwnd, None);
            Some(0)
        }
        WM_COMMAND => {
            let cmd_id = (w_param & 0xFFFF) as u32;
            handle_menu_command(&mut state, hwnd, cmd_id).then_some(0)
        }
        WM_SETFOCUS => {
            state.caret_visible = true;
            set_timer(hwnd, CARET_TIMER_ID, CARET_BLINK_MS);
            invalidate_rect(hwnd, None);
            Some(0)
        }
        WM_KILLFOCUS => {
            state.bar.hide();
            state.caret_visible = false;
            kill_timer(hwnd, CARET_TIMER_ID);
            state.autosave_if_dirty();
            let effects = state.session.on_focus_lost();
            state.apply_effects(hwnd, &effects);
            invalidate_rect(hwnd, None);
            Some(0)
        }
        WM_MOVE => {
            state.bar.hide();
            None
        }
        WM_IME_STARTCOMPOSITION => {
            state.ime_composing = true;
            state.bar.hide();
            None
        }
        WM_IME_ENDCOMPOSITION => {
            state.ime_composing = false;
            None
        }
        WM_CHAR => {
            input::handle_char(&mut state, hwnd, w_param);
            Some(0)
        }
        WM_KEYDOWN => {
            input::handle_keydown(&mut state, hwnd, w_param);
            Some(0)
        }
        WM_SYSKEYDOWN => input::handle_syskeydown(&mut state, hwnd, w_param, l_param).then_some(0),
        WM_SYSCHAR => input::is_alt_digit_syschar(w_param).then_some(0),
        WM_LBUTTONDOWN => {
            input::handle_lbutton_down(&mut state, hwnd, l_param);
            Some(0)
        }
        WM_MOUSEMOVE => {
            input::handle_mouse_move(&mut state, hwnd, w_param, l_param);
            Some(0)
        }
        WM_LBUTTONUP => {
            input::handle_lbutton_up(&mut state);
            Some(0)
        }
        WM_MOUSEWHEEL => {
            state.bar.hide();
            input::handle_mouse_wheel(&mut state, hwnd, w_param);
            Some(0)
        }
        msg if msg == WM_BAR_COMMIT => {
            let before_text = state.session.document().text().to_string();
            let effects = state.session.apply_command(Command::Commit(w_param));
            if state.session.document().text() != before_text {
                state.mark_dirty(hwnd);
            }
            state.apply_effects(hwnd, &effects);
            Some(0)
        }
        msg if msg == WM_BAR_DISMISS => {
            let effects = state.session.apply_command(Command::Dismiss);
            state.apply_effects(hwnd, &effects);
            Some(0)
        }
        WM_CLOSE => {
            state.bar.hide();
            if !handle_close_action(&mut state, hwnd) {
                return Some(0);
            }
            None
        }
        WM_DESTROY => {
            state.bar.hide();
            kill_timer(hwnd, CARET_TIMER_ID);
            kill_timer(hwnd, DEADLINE_TIMER_ID);
            kill_timer(hwnd, POLL_TIMER_ID);
            kill_timer(hwnd, AUTOSAVE_TIMER_ID);
            state.worker = None;
            if state.hotkey_registered {
                unregister_hotkey(hwnd, HOTKEY_ID);
            }
            post_quit(0);
            Some(0)
        }
        _ => None,
    }
}
