mod settings_bridge;
mod tray_menu;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use tw_core::{Epoch, TranslationRequest};
use tw_provider::TranslationResult;
use tw_ui_win::candidate_bar::{CandidateBar, BAR_CLASS, WM_BAR_COMMIT, WM_BAR_DISMISS};
use tw_ui_win::Hwnd;

use crate::ffi::{
    self, create_win_ex, destroy_window, find_own_window_rect, kill_timer, post_quit,
    register_hotkey, register_window_class, run_message_loop, set_host_handler, set_timer,
    unregister_hotkey, Handle, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_TIMER, WS_POPUP,
};
use crate::flow::{
    Flow, Intent, HIDE_BAR_TIMER_ID, POLL_CLIP_TIMER_ID, POLL_WORKER_TIMER_ID,
    RESTORE_CLIP_TIMER_ID, WORKER_POLL_MS,
};
use crate::hook::{decode_key_event, KeyAction, KeyHook, WM_GLOBAL_KEY};
use crate::mouse::{
    decide_mouse_up, decode_point, is_drag, point_in_rect, resolve_hotkey_anchor, MouseHook,
    MouseUpAction, AUTO_COOLDOWN_MS, WM_MOUSE_DOWN, WM_MOUSE_UP,
};
use crate::settings::{self, SettingsSnapshot};
use crate::tray::{TrayIcon, WM_TRAY_ICON};
use crate::{emit_log, GlobalConfig};

const HOST_CLASS: &str = "TranslatorWriterGlobal";
const HOTKEY_READ_ID: i32 = 1;
const HOTKEY_QUIT_ID: i32 = 2;
const FALLBACK_READ_HOTKEY: (u32, u32) = (0x0007, b'T' as u32);
const RELOAD_CONFIG_TIMER_ID: usize = 9;
const RELOAD_CONFIG_INTERVAL_MS: u32 = 2_000;
const AUTO_DRAG_TIMER_ID: usize = 10;
const AUTO_DRAG_DELAY_MS: u32 = 150;

pub(super) struct HostState {
    pub(super) flow: Flow,
    pub(super) bar: CandidateBar,
    pub(super) hook: KeyHook,
    pub(super) mouse: MouseHook,
    pub(super) tray: TrayIcon,
    pub(super) auto_on_select: bool,
    pub(super) always_on_top: bool,
    pub(super) last_down: Option<(i32, i32)>,
    pub(super) last_up: Option<(i32, i32, Instant)>,
    pub(super) last_capture_at: Option<Instant>,
    pub(super) pending_auto_anchor: Option<(i32, i32)>,
    pub(super) persist_settings: Option<Box<dyn Fn(SettingsSnapshot)>>,
    pub(super) reload: Option<Box<dyn Fn() -> Option<SettingsSnapshot>>>,
    pub(super) tx: Option<Sender<TranslationRequest>>,
    pub(super) rx: Receiver<TranslationResult>,
    pub(super) in_flight: usize,
    pub(super) latest_sent_epoch: Option<Epoch>,
    pub(super) poll_active: bool,
    pub(super) read_hotkey_registered: bool,
    pub(super) quit_hotkey_registered: bool,
    pub(super) log: Option<fn(&str)>,
}

fn format_hotkey(mods: u32, vk: u32) -> String {
    let mut parts: Vec<String> = [
        (0x0002, "Ctrl"),
        (0x0001, "Alt"),
        (0x0004, "Shift"),
        (0x0008, "Win"),
    ]
    .iter()
    .filter(|&&(flag, _)| (mods & flag) != 0)
    .map(|&(_, name)| name.to_string())
    .collect();
    let key = match vk {
        0x20 => "Space".to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        b if (0x30..=0x39).contains(&b) || (0x41..=0x5A).contains(&b) => {
            char::from(b as u8).to_string()
        }
        other => format!("0x{other:02X}"),
    };
    parts.push(key);
    parts.join("+")
}

fn register_optional_hotkey(
    hwnd: Handle,
    id: i32,
    combo: (u32, u32),
    label: &str,
    log: Option<fn(&str)>,
) -> bool {
    let ok = register_hotkey(hwnd, id, combo.0, combo.1).is_ok();
    emit_log(
        log,
        &format!(
            "global {label} registered={ok} combo={}",
            format_hotkey(combo.0, combo.1)
        ),
    );
    ok
}

fn unregister_all(hwnd: Handle, read: bool, quit: bool) {
    for &(id, ok) in &[(HOTKEY_READ_ID, read), (HOTKEY_QUIT_ID, quit)] {
        if ok {
            unregister_hotkey(hwnd, id);
        }
    }
}

impl HostState {
    fn poll_worker(&mut self, host: Handle) {
        let mut completed = Vec::new();
        let mut disconnected = false;
        loop {
            match self.rx.try_recv() {
                Ok(item) => completed.push(item),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            self.in_flight = 0;
        }
        for res in completed {
            if self.latest_sent_epoch == Some(res.epoch) {
                self.in_flight = 0;
            } else {
                self.in_flight = self.in_flight.saturating_sub(1);
            }
            self.flow
                .on_translation(host, &mut self.bar, &mut self.hook, res.epoch, res.result);
        }
        if self.in_flight == 0 && self.poll_active {
            kill_timer(host, POLL_WORKER_TIMER_ID);
            self.poll_active = false;
        }
    }

    pub(super) fn sync_mouse_hook(&mut self, host: Handle) {
        if self.auto_on_select {
            if !self.mouse.install(host) {
                emit_log(self.log, "mouse hook install failed");
            }
        } else {
            kill_timer(host, AUTO_DRAG_TIMER_ID);
            self.pending_auto_anchor = None;
            self.mouse.uninstall();
        }
    }

    fn on_mouse_down(&mut self, host: Handle, pt: (i32, i32)) {
        let bar_vis = self.flow.is_bar_visible();
        emit_log(
            self.log,
            &format!("mouse down x={} y={} bar={bar_vis}", pt.0, pt.1),
        );
        kill_timer(host, AUTO_DRAG_TIMER_ID);
        self.pending_auto_anchor = None;
        if bar_vis {
            if let Some(rect) = find_own_window_rect(BAR_CLASS) {
                if point_in_rect(pt, rect) {
                    self.last_down = None;
                    return;
                }
            }
            self.flow
                .dismiss_with_reason(host, &mut self.bar, &mut self.hook, "outside");
        }
        self.last_down = Some(pt);
    }

    fn on_mouse_up(&mut self, host: Handle, pt: (i32, i32)) {
        let now = Instant::now();
        self.last_up = Some((pt.0, pt.1, now));
        let Some(down) = self.last_down.take() else {
            return;
        };
        let (dx, dy) = (pt.0 - down.0, pt.1 - down.1);
        let drag_ok = is_drag(down, pt);
        let bar_vis = self.flow.is_bar_visible();
        let cooling = self.last_capture_at.is_some_and(|prev| {
            now.saturating_duration_since(prev) < Duration::from_millis(AUTO_COOLDOWN_MS)
        });
        emit_log(
            self.log,
            &format!("mouse up dx={dx} dy={dy} drag={drag_ok} bar={bar_vis}"),
        );
        match decide_mouse_up(self.auto_on_select, drag_ok, bar_vis, cooling) {
            MouseUpAction::Ignore => return,
            MouseUpAction::DismissThenStart => {
                self.flow
                    .dismiss_with_reason(host, &mut self.bar, &mut self.hook, "outside");
            }
            MouseUpAction::Start => {}
        }
        emit_log(self.log, &format!("auto start anchor={},{}", pt.0, pt.1));
        self.pending_auto_anchor = Some(pt);
        set_timer(host, AUTO_DRAG_TIMER_ID, AUTO_DRAG_DELAY_MS);
    }

    fn on_auto_drag_timer(&mut self, host: Handle) {
        kill_timer(host, AUTO_DRAG_TIMER_ID);
        if !self.auto_on_select {
            self.pending_auto_anchor = None;
            return;
        }
        let anchor = self
            .pending_auto_anchor
            .take()
            .or_else(|| self.last_up.map(|(x, y, _)| (x, y)))
            .unwrap_or_else(ffi::get_cursor_pos);
        self.last_capture_at = Some(Instant::now());
        self.flow.start_capture(
            host,
            &mut self.bar,
            &mut self.hook,
            Intent::Ask,
            anchor,
            true,
        );
    }

    pub(super) fn start_with_cursor(&mut self, host: Handle, intent: Intent) {
        kill_timer(host, AUTO_DRAG_TIMER_ID);
        self.pending_auto_anchor = None;
        let anchor = ffi::get_cursor_pos();
        self.last_capture_at = Some(Instant::now());
        self.flow
            .start_capture(host, &mut self.bar, &mut self.hook, intent, anchor, false);
    }

    fn on_hotkey_capture(&mut self, host: Handle, id: usize, intent: Intent) {
        kill_timer(host, AUTO_DRAG_TIMER_ID);
        self.pending_auto_anchor = None;
        let fg_class = ffi::get_class_name(ffi::get_foreground_window());
        emit_log(
            self.log,
            &format!("global hotkey received id={id} fg_class={fg_class}"),
        );
        let anchor = resolve_hotkey_anchor(self.last_up, Instant::now(), ffi::get_cursor_pos());
        self.last_capture_at = Some(Instant::now());
        self.flow
            .start_capture(host, &mut self.bar, &mut self.hook, intent, anchor, false);
    }

    fn send_translation(&mut self, host: Handle, req: TranslationRequest) {
        if let Some(tx) = self.tx.as_ref() {
            let epoch = req.epoch;
            if tx.send(req).is_ok() {
                self.in_flight += 1;
                self.latest_sent_epoch = Some(epoch);
                if !self.poll_active {
                    set_timer(host, POLL_WORKER_TIMER_ID, WORKER_POLL_MS);
                    self.poll_active = true;
                }
            }
        }
    }
}

fn dispatch_host(
    shared: &Rc<RefCell<HostState>>,
    hwnd: Handle,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> Option<isize> {
    let Ok(mut st) = shared.try_borrow_mut() else {
        return None;
    };
    let s = &mut *st;
    match msg {
        WM_HOTKEY if w_param == HOTKEY_READ_ID as usize => {
            s.on_hotkey_capture(hwnd, w_param, Intent::Ask);
            Some(0)
        }
        WM_HOTKEY if w_param == HOTKEY_QUIT_ID as usize => {
            let fg_class = ffi::get_class_name(ffi::get_foreground_window());
            emit_log(
                s.log,
                &format!("global hotkey received id={w_param} fg_class={fg_class}"),
            );
            drop(st);
            destroy_window(hwnd);
            Some(0)
        }
        WM_TIMER => match w_param {
            POLL_CLIP_TIMER_ID => {
                if let Some(req) = s.flow.poll_capture_step(hwnd, &mut s.bar, &mut s.hook) {
                    s.send_translation(hwnd, req);
                }
                Some(0)
            }
            POLL_WORKER_TIMER_ID => {
                s.poll_worker(hwnd);
                Some(0)
            }
            RESTORE_CLIP_TIMER_ID => {
                s.flow.on_restore_timer(hwnd);
                Some(0)
            }
            HIDE_BAR_TIMER_ID => {
                s.flow.on_auto_hide_timer(hwnd, &mut s.bar, &mut s.hook);
                Some(0)
            }
            RELOAD_CONFIG_TIMER_ID => {
                s.poll_reload_config(hwnd);
                Some(0)
            }
            AUTO_DRAG_TIMER_ID => {
                s.on_auto_drag_timer(hwnd);
                Some(0)
            }
            _ => None,
        },
        m if m == WM_MOUSE_DOWN => {
            s.on_mouse_down(hwnd, decode_point(w_param, l_param));
            Some(0)
        }
        m if m == WM_MOUSE_UP => {
            s.on_mouse_up(hwnd, decode_point(w_param, l_param));
            Some(0)
        }
        m if m == WM_TRAY_ICON => {
            tray_menu::handle_tray_icon(st, shared, hwnd, l_param);
            Some(0)
        }
        WM_COMMAND => tray_menu::handle_tray_command(st, shared, hwnd, (w_param & 0xFFFF) as u32),
        m if m == WM_GLOBAL_KEY => {
            if let Some((action, reason)) = decode_key_event(w_param, l_param) {
                s.flow
                    .on_action_with_reason(hwnd, &mut s.bar, &mut s.hook, action, reason);
            }
            Some(0)
        }
        m if m == WM_BAR_COMMIT => {
            s.flow.on_bar_click(hwnd, &mut s.bar, &mut s.hook, w_param);
            Some(0)
        }
        m if m == WM_BAR_DISMISS => {
            s.flow
                .on_action_with_reason(hwnd, &mut s.bar, &mut s.hook, KeyAction::Cancel, "esc");
            Some(0)
        }
        WM_CLOSE => {
            drop(st);
            destroy_window(hwnd);
            Some(0)
        }
        WM_DESTROY => {
            settings::close_if_open();
            s.flow.dismiss(hwnd, &mut s.bar, &mut s.hook);
            s.flow.flush_pending_restore(hwnd);
            s.tray.remove();
            kill_timer(hwnd, POLL_WORKER_TIMER_ID);
            kill_timer(hwnd, RELOAD_CONFIG_TIMER_ID);
            kill_timer(hwnd, AUTO_DRAG_TIMER_ID);
            s.mouse.uninstall();
            s.poll_active = false;
            unregister_all(hwnd, s.read_hotkey_registered, s.quit_hotkey_registered);
            drop(s.tx.take());
            post_quit(0);
            Some(0)
        }
        _ => None,
    }
}

pub fn run(cfg: GlobalConfig) -> Result<(), String> {
    ffi::enable_dpi_awareness();
    register_window_class(HOST_CLASS, false)
        .map_err(|code| format!("RegisterClassW thất bại (mã lỗi {code})"))?;
    let hwnd = create_win_ex(
        0,
        HOST_CLASS,
        "",
        WS_POPUP,
        (0, 0, 0, 0),
        std::ptr::null_mut(),
        0,
    )
    .map_err(|code| format!("CreateWindowExW thất bại (mã lỗi {code})"))?;

    let mut fallback_notice = false;
    let read_hotkey_registered =
        if register_hotkey(hwnd, HOTKEY_READ_ID, cfg.hotkey.0, cfg.hotkey.1).is_ok() {
            let combo = format_hotkey(cfg.hotkey.0, cfg.hotkey.1);
            emit_log(cfg.log, &format!("global hotkey registered combo={combo}"));
            true
        } else if register_hotkey(
            hwnd,
            HOTKEY_READ_ID,
            FALLBACK_READ_HOTKEY.0,
            FALLBACK_READ_HOTKEY.1,
        )
        .is_ok()
        {
            let combo = format_hotkey(FALLBACK_READ_HOTKEY.0, FALLBACK_READ_HOTKEY.1);
            emit_log(
                cfg.log,
                &format!("global hotkey registered combo={combo} (fallback)"),
            );
            fallback_notice = true;
            true
        } else {
            destroy_window(hwnd);
            return Err("Không đăng ký được hotkey toàn cục".to_string());
        };

    let quit_hotkey_registered = register_optional_hotkey(
        hwnd,
        HOTKEY_QUIT_ID,
        cfg.quit_hotkey,
        "quit_hotkey",
        cfg.log,
    );

    let (tx, rx) = match settings_bridge::spawn_default_worker(cfg.spawn_worker) {
        Ok(channels) => channels,
        Err(err) => {
            unregister_all(hwnd, read_hotkey_registered, quit_hotkey_registered);
            destroy_window(hwnd);
            return Err(err);
        }
    };

    let dpi = ffi::get_dpi_for_system();
    let bar = CandidateBar::new(Hwnd::from_raw(hwnd), dpi, cfg.bar_font_pt);
    let tray = TrayIcon::add(hwnd);
    let has_reload = cfg.reload.is_some();
    let mut state = HostState {
        flow: Flow::new(
            cfg.my_lang,
            cfg.partner_lang,
            cfg.read_source,
            cfg.persist_partner,
            cfg.bar_font_pt,
            cfg.log,
        ),
        bar,
        hook: KeyHook::new(),
        mouse: MouseHook::new(),
        tray,
        auto_on_select: cfg.auto_on_select,
        always_on_top: cfg.always_on_top,
        last_down: None,
        last_up: None,
        last_capture_at: None,
        pending_auto_anchor: None,
        persist_settings: cfg.persist_settings,
        reload: cfg.reload,
        tx: Some(tx),
        rx,
        in_flight: 0,
        latest_sent_epoch: None,
        poll_active: false,
        read_hotkey_registered,
        quit_hotkey_registered,
        log: cfg.log,
    };
    state.sync_mouse_hook(hwnd);

    let shared = Rc::new(RefCell::new(state));
    let handler_state = Rc::clone(&shared);
    set_host_handler(Some(Rc::new(move |win, msg, w_param, l_param| {
        dispatch_host(&handler_state, win, msg, w_param, l_param)
    })));
    if has_reload {
        set_timer(hwnd, RELOAD_CONFIG_TIMER_ID, RELOAD_CONFIG_INTERVAL_MS);
    }

    if fallback_notice {
        if let Ok(mut st) = shared.try_borrow_mut() {
            let anchor = ffi::get_cursor_pos();
            let s = &mut *st;
            s.flow.show_notice_at(
                hwnd,
                &mut s.bar,
                cfg.my_lang,
                anchor,
                "Hotkey trùng, dùng Ctrl+Alt+Shift+T",
            );
        }
    }

    run_message_loop();
    set_host_handler(None);
    Ok(())
}
