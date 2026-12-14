use std::time::Instant;

use tw_core::{Command, Effect, KeyCode, KeyEvent, Language, LanguagePair};

use crate::ffi::{
    append_menu_item, append_submenu, check_menu_item, create_menu_bar, create_popup_menu,
    destroy_menu, draw_menu_bar, get_clipboard_text, invalidate_rect, is_key_down, register_hotkey,
    release_capture, set_clipboard_text, set_focus, set_menu, show_info_box, Hmenu, Hwnd, MOD_ALT,
    MOD_CONTROL, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT,
    VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use crate::help::help_text;
use crate::render::{clamp_scroll, PADDING_X, PADDING_Y};
use crate::text_layout::hit_test;
use crate::window::WindowState;

pub const HOTKEY_ID: i32 = 1;
const MENU_SOURCE_BASE: u32 = 100;
const MENU_TARGET_BASE: u32 = 200;
const MENU_SWAP_ID: u32 = 300;
const MENU_HELP_SHORTCUTS: u32 = 400;
const MENU_HELP_ABOUT: u32 = 401;
const MENU_LANGS: [(Language, &str); 5] = [
    (Language::Vi, "Việt (vi)"),
    (Language::En, "Anh (en)"),
    (Language::Ja, "Nhật (ja)"),
    (Language::Ko, "Hàn (ko)"),
    (Language::Zh, "Trung (zh-CN)"),
];

const LATENCY_CAP: usize = 512;
const LATENCY_REPORT_EVERY: usize = 200;

pub(crate) struct LatencyTracker {
    samples_us: [u64; LATENCY_CAP],
    len: usize,
    head: usize,
    since_report: usize,
}

impl LatencyTracker {
    pub fn new() -> Self {
        Self {
            samples_us: [0; LATENCY_CAP],
            len: 0,
            head: 0,
            since_report: 0,
        }
    }

    pub fn record(&mut self, micros: u64) -> Option<f64> {
        self.samples_us[self.head] = micros;
        self.head = (self.head + 1) % LATENCY_CAP;
        self.len = (self.len + 1).min(LATENCY_CAP);
        self.since_report += 1;
        if self.since_report < LATENCY_REPORT_EVERY {
            return None;
        }
        self.since_report = 0;
        let mut sorted = self.samples_us;
        let active = sorted.get_mut(..self.len)?;
        active.sort_unstable();
        let idx = ((self.len * 99) / 100).min(self.len.saturating_sub(1));
        active.get(idx).map(|&us| us as f64 / 1000.0)
    }
}

pub fn setup_hotkey(hwnd: Hwnd, primary: (u32, u32), label: &str) -> (bool, Option<String>) {
    if register_hotkey(hwnd, HOTKEY_ID, primary.0, primary.1).is_ok() {
        return (true, None);
    }
    let fallback = (MOD_CONTROL | MOD_ALT, b'T' as u32);
    if primary != fallback && register_hotkey(hwnd, HOTKEY_ID, fallback.0, fallback.1).is_ok() {
        return (
            true,
            Some(format!(
                "Không đăng ký được phím tắt {label}. Đã chuyển sang Ctrl+Alt+T."
            )),
        );
    }
    (
        false,
        Some(format!(
            "Không đăng ký được phím tắt {label} hoặc Ctrl+Alt+T. Ứng dụng chạy không có phím tắt toàn cục."
        )),
    )
}

pub fn build_language_menu(hwnd: Hwnd, pair: LanguagePair) -> Option<Hmenu> {
    let bar = create_menu_bar()?;
    let src_pop = create_popup_menu()?;
    let Some(dst_pop) = create_popup_menu() else {
        destroy_menu(src_pop);
        destroy_menu(bar);
        return None;
    };
    for (idx, (_, label)) in MENU_LANGS.iter().enumerate() {
        let id_off = idx as u32;
        if !append_menu_item(src_pop, MENU_SOURCE_BASE + id_off, label)
            || !append_menu_item(dst_pop, MENU_TARGET_BASE + id_off, label)
        {
            destroy_menu(src_pop);
            destroy_menu(dst_pop);
            destroy_menu(bar);
            return None;
        }
    }
    if !append_submenu(bar, src_pop, "Nguồn") {
        destroy_menu(src_pop);
        destroy_menu(dst_pop);
        destroy_menu(bar);
        return None;
    }
    if !append_submenu(bar, dst_pop, "Đích") {
        destroy_menu(dst_pop);
        destroy_menu(bar);
        return None;
    }
    if !append_menu_item(bar, MENU_SWAP_ID, "Đảo chiều") {
        destroy_menu(bar);
        return None;
    }
    let Some(help_pop) = create_popup_menu() else {
        destroy_menu(bar);
        return None;
    };
    if !append_menu_item(help_pop, MENU_HELP_SHORTCUTS, "Phím tắt…")
        || !append_menu_item(help_pop, MENU_HELP_ABOUT, "Giới thiệu TranslatorInput")
        || !append_submenu(bar, help_pop, "Trợ giúp")
    {
        destroy_menu(help_pop);
        destroy_menu(bar);
        return None;
    }
    if !set_menu(hwnd, bar) {
        destroy_menu(bar);
        return None;
    }
    sync_menu_checks(bar, pair);
    draw_menu_bar(hwnd);
    Some(bar)
}

fn sync_menu_checks(menu: Hmenu, pair: LanguagePair) {
    for (idx, (lang, _)) in MENU_LANGS.iter().enumerate() {
        let id_off = idx as u32;
        check_menu_item(menu, MENU_SOURCE_BASE + id_off, *lang == pair.source);
        check_menu_item(menu, MENU_TARGET_BASE + id_off, *lang == pair.target);
    }
}

pub fn handle_menu_command(state: &mut WindowState, hwnd: Hwnd, cmd_id: u32) -> bool {
    if cmd_id == MENU_HELP_SHORTCUTS {
        show_info_box(hwnd, "TranslatorInput — Phím tắt", &help_text());
        invalidate_rect(hwnd, None);
        return true;
    }
    if cmd_id == MENU_HELP_ABOUT {
        show_info_box(
            hwnd,
            "TranslatorInput",
            &format!(
                "TranslatorInput — editor phụ của TranslatorWriter\nPhiên bản {}",
                env!("CARGO_PKG_VERSION")
            ),
        );
        invalidate_rect(hwnd, None);
        return true;
    }
    let cur = state.session.pair();
    let effects = match cmd_id {
        100..=104 => {
            let lang = MENU_LANGS[(cmd_id - MENU_SOURCE_BASE) as usize].0;
            let next = if lang == cur.target {
                LanguagePair::new(lang, cur.source)
            } else {
                LanguagePair::new(lang, cur.target)
            };
            state.session.set_pair(next)
        }
        200..=204 => {
            let lang = MENU_LANGS[(cmd_id - MENU_TARGET_BASE) as usize].0;
            state.session.set_target_language(lang)
        }
        MENU_SWAP_ID => state.session.swap_languages(),
        _ => return false,
    };
    state.cancel_deadline_timer(hwnd);
    state.layout_dirty = true;
    state.apply_effects(hwnd, &effects);
    state.bar.hide();
    let updated = state.session.pair();
    if let Some(menu) = state.menu {
        sync_menu_checks(menu, updated);
        draw_menu_bar(hwnd);
    }
    if let Some(hooks) = state.hooks.as_mut() {
        hooks.on_pair_change(updated);
    }
    invalidate_rect(hwnd, None);
    true
}

pub fn handle_char(state: &mut WindowState, hwnd: Hwnd, w_param: usize) {
    let Ok(unit) = u16::try_from(w_param) else {
        return;
    };
    let ctrl = is_key_down(VK_CONTROL);
    let alt = is_key_down(VK_MENU);
    // Bỏ qua tổ hợp phím tắt Ctrl (trừ AltGr vốn đồng thời bật Ctrl+Alt trên Windows).
    if ctrl && !alt {
        return;
    }
    if (0xD800..=0xDBFF).contains(&unit) {
        state.pending_high_surrogate = Some(unit);
        return;
    }
    let ch = if (0xDC00..=0xDFFF).contains(&unit) {
        let Some(high) = state.pending_high_surrogate.take() else {
            return;
        };
        let cp = 0x10000 + (((u32::from(high) - 0xD800) << 10) | (u32::from(unit) - 0xDC00));
        let Some(c) = char::from_u32(cp) else {
            return;
        };
        c
    } else {
        state.pending_high_surrogate = None;
        let Some(c) = char::from_u32(u32::from(unit)) else {
            return;
        };
        c
    };

    if u32::from(ch) < 0x20 || ch == '\u{007F}' {
        return;
    }

    let started = Instant::now();
    let before_text = state.session.document().text().to_string();
    let effects = state.session.on_char(ch);
    if state.session.document().text() != before_text {
        state.mark_dirty(hwnd);
    }
    state.apply_effects(hwnd, &effects);
    let elapsed_us = started.elapsed().as_micros().min(u64::MAX as u128) as u64;
    if let Some(p99_ms) = state.latency.record(elapsed_us) {
        if let Some(hooks) = state.hooks.as_mut() {
            hooks.log_info(&format!("keystroke p99={p99_ms:.2}ms"));
        }
    }
}

pub fn handle_keydown(state: &mut WindowState, hwnd: Hwnd, w_param: usize) {
    let ctrl = is_key_down(VK_CONTROL);
    let alt = is_key_down(VK_MENU);
    let shift = is_key_down(VK_SHIFT);

    if ctrl && !alt {
        match w_param {
            0x4F if !shift => {
                state.open_file(hwnd);
                return;
            }
            0x53 if !shift => {
                state.save_file(hwnd);
                return;
            }
            0x43 if !shift => {
                copy_selection(state, hwnd);
                return;
            }
            0x58 if !shift => {
                cut_selection(state, hwnd);
                return;
            }
            0x56 if !shift => {
                paste_clipboard(state, hwnd);
                return;
            }
            _ => {}
        }
    }

    let Some(ev) = translate_keydown(w_param, ctrl, alt, shift) else {
        return;
    };
    let before_text = state.session.document().text().to_string();
    let effects = state.session.on_key(ev);
    if state.session.document().text() != before_text {
        state.mark_dirty(hwnd);
    }
    state.apply_effects(hwnd, &effects);
}

pub fn handle_syskeydown(
    state: &mut WindowState,
    hwnd: Hwnd,
    w_param: usize,
    l_param: isize,
) -> bool {
    let alt = (l_param & (1 << 29)) != 0 || is_key_down(VK_MENU);
    let ctrl = is_key_down(VK_CONTROL);
    if ctrl || !alt || !(0x31..=0x39).contains(&w_param) {
        return false;
    }
    let ev = KeyEvent {
        ch: None,
        code: KeyCode::Digit((w_param - 0x30) as u8),
        ctrl: false,
        alt: true,
        shift: is_key_down(VK_SHIFT),
    };
    let before_text = state.session.document().text().to_string();
    let effects = state.session.on_key(ev);
    if state.session.document().text() != before_text {
        state.mark_dirty(hwnd);
    }
    state.apply_effects(hwnd, &effects);
    true
}

pub fn is_alt_digit_syschar(w_param: usize) -> bool {
    (0x31..=0x39).contains(&w_param) && !is_key_down(VK_CONTROL)
}

fn translate_keydown(vk: usize, ctrl: bool, alt: bool, shift: bool) -> Option<KeyEvent> {
    if ctrl && !alt {
        let ch = match vk {
            0x41 => Some('a'),
            0x5A => Some('z'),
            0x59 => Some('y'),
            _ if vk == VK_SPACE => Some(' '),
            _ => None,
        };
        if ch.is_some() {
            return Some(KeyEvent {
                ch,
                code: KeyCode::Char,
                ctrl,
                alt,
                shift,
            });
        }
    }

    let code = match vk {
        VK_TAB => KeyCode::Tab,
        VK_RETURN => KeyCode::Enter,
        VK_ESCAPE => KeyCode::Esc,
        VK_UP => KeyCode::Up,
        VK_DOWN => KeyCode::Down,
        VK_LEFT => KeyCode::Left,
        VK_RIGHT => KeyCode::Right,
        VK_HOME => KeyCode::Home,
        VK_END => KeyCode::End,
        VK_BACK => KeyCode::Backspace,
        VK_DELETE => KeyCode::Delete,
        _ => return None,
    };
    Some(KeyEvent {
        ch: None,
        code,
        ctrl,
        alt,
        shift,
    })
}

fn copy_selection(state: &mut WindowState, hwnd: Hwnd) {
    let doc = state.session.document();
    if let Some(sel) = doc.selection() {
        if let Some(slice) = doc.text().get(sel.start..sel.end) {
            set_clipboard_text(hwnd, slice);
        }
    }
    let effects = state.session.apply_command(Command::Dismiss);
    state.apply_effects(hwnd, &effects);
}

fn cut_selection(state: &mut WindowState, hwnd: Hwnd) {
    let Some(sel) = state.session.document().selection() else {
        return;
    };
    let Some(slice) = state.session.document().text().get(sel.start..sel.end) else {
        return;
    };
    if !set_clipboard_text(hwnd, slice) {
        return;
    }
    let mut effects = state.session.on_key(KeyEvent {
        ch: None,
        code: KeyCode::Delete,
        ctrl: false,
        alt: false,
        shift: false,
    });
    effects.extend(state.session.apply_command(Command::Dismiss));
    state.mark_dirty(hwnd);
    state.apply_effects(hwnd, &effects);
}

fn paste_clipboard(state: &mut WindowState, hwnd: Hwnd) {
    let Some(text) = get_clipboard_text(hwnd) else {
        return;
    };
    if text.is_empty() && state.session.document().selection().is_none() {
        return;
    }
    let effects = state.session.insert_text(&text);
    state.mark_dirty(hwnd);
    state.apply_effects(hwnd, &effects);
}

fn unpack_coords(l_param: isize) -> (i32, i32) {
    let x = ((l_param & 0xFFFF) as u16) as i16 as i32;
    let y = (((l_param >> 16) & 0xFFFF) as u16) as i16 as i32;
    (x, y)
}

pub fn handle_lbutton_down(state: &mut WindowState, hwnd: Hwnd, l_param: isize) {
    set_focus(hwnd);
    if state.ensure_layout() {
        state.update_title(hwnd);
    }
    let (cx, cy) = unpack_coords(l_param);
    let pos = hit_test(
        &state.layout,
        cx - PADDING_X + state.scroll_x,
        cy - PADDING_Y + state.scroll_y,
    );
    state.drag_anchor = Some(pos);
    crate::ffi::set_capture(hwnd);
    let effects = state.session.on_caret_move(pos);
    let final_effects = if effects.is_empty() {
        vec![Effect::Redraw { caret_moved: false }]
    } else {
        effects
    };
    state.apply_effects(hwnd, &final_effects);
}

pub fn handle_mouse_move(state: &mut WindowState, hwnd: Hwnd, w_param: usize, l_param: isize) {
    let Some(anchor) = state.drag_anchor else {
        return;
    };
    if (w_param & 0x0001) == 0 {
        state.drag_anchor = None;
        release_capture();
        return;
    }
    if state.ensure_layout() {
        state.update_title(hwnd);
    }
    let (cx, cy) = unpack_coords(l_param);
    let pos = hit_test(
        &state.layout,
        cx - PADDING_X + state.scroll_x,
        cy - PADDING_Y + state.scroll_y,
    );
    let effects = state.session.set_selection_range(anchor, pos);
    state.apply_effects(hwnd, &effects);
}

pub fn handle_lbutton_up(state: &mut WindowState) {
    if state.drag_anchor.take().is_some() {
        release_capture();
    }
}

pub fn handle_mouse_wheel(state: &mut WindowState, hwnd: Hwnd, w_param: usize) {
    if state.ensure_layout() {
        state.update_title(hwnd);
    }
    let delta = ((w_param >> 16) as u16) as i16 as i32;
    let line_h = state.layout.lines.first().map_or(16, |l| l.height()).max(1);
    let step = (delta / 120) * line_h * 3;
    if step == 0 {
        return;
    }
    state.scroll_y -= step;
    let rc = crate::ffi::client_rect(hwnd);
    clamp_scroll(
        &state.layout,
        rc.right - rc.left,
        rc.bottom - rc.top,
        &mut state.scroll_x,
        &mut state.scroll_y,
    );
    crate::ffi::invalidate_rect(hwnd, None);
}
