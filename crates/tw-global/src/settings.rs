use std::ptr::null_mut;
use std::rc::Rc;

use tw_core::Language;

use crate::ffi::{
    self, Handle, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    IDCANCEL, IDOK, VK_ESCAPE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_KEYDOWN, WS_CAPTION, WS_CHILD,
    WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const SETTINGS_CLASS: &str = "TranslatorWriterSettings";

const IDC_MY_LANG: usize = 1001;
const IDC_PARTNER_LANG: usize = 1002;
const IDC_READ_SOURCE: usize = 1003;
const IDC_AUTO: usize = 1004;
const IDC_PREVIEW_READ: usize = 1005;
const IDC_PREVIEW_REPLY: usize = 1006;
const IDC_TOPMOST: usize = 1007;
const IDC_WARN: usize = 1008;

const BASE_WIDTH: i32 = 420;
const BASE_HEIGHT: i32 = 290;

const LANG_OPTIONS: [(Language, &str); 5] = [
    (Language::Vi, "Tiếng Việt"),
    (Language::En, "Tiếng Anh"),
    (Language::Ja, "Tiếng Nhật"),
    (Language::Ko, "Tiếng Hàn"),
    (Language::Zh, "Tiếng Trung"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSnapshot {
    pub my_lang: Language,
    pub partner_lang: Language,
    pub read_source: Option<Language>,
    pub auto_on_select: bool,
    pub always_on_top: bool,
}

fn lang_label(lang: Language) -> &'static str {
    for &(item, label) in &LANG_OPTIONS {
        if item == lang {
            return label;
        }
    }
    "Tiếng Việt"
}

fn lang_index(lang: Language) -> usize {
    LANG_OPTIONS
        .iter()
        .position(|&(item, _)| item == lang)
        .unwrap_or(0)
}

fn index_to_lang(idx: usize) -> Language {
    LANG_OPTIONS
        .get(idx)
        .map_or(Language::Vi, |&(lang, _)| lang)
}

pub fn validate_settings(snap: &SettingsSnapshot) -> Result<(), &'static str> {
    if snap.my_lang == snap.partner_lang {
        return Err("Hai ngôn ngữ phải khác nhau");
    }
    Ok(())
}

pub fn format_preview(
    my: Language,
    partner: Language,
    read_source: Option<Language>,
) -> (String, String) {
    let src_label = read_source.map_or("Tự nhận", lang_label);
    let read = format!("Đọc: {src_label} → {}", lang_label(my));
    let reply = format!("Trả lời: {} → {}", lang_label(my), lang_label(partner));
    (read, reply)
}

struct DialogControls {
    my_combo: Handle,
    partner_combo: Handle,
    read_combo: Handle,
    auto_check: Handle,
    topmost_check: Handle,
    preview_read: Handle,
    preview_reply: Handle,
    warn_label: Handle,
    icons: (Handle, Handle),
}

impl DialogControls {
    fn snapshot(&self) -> SettingsSnapshot {
        let my_idx = ffi::combo_get_cur_sel(self.my_combo).unwrap_or(0);
        let partner_idx = ffi::combo_get_cur_sel(self.partner_combo).unwrap_or(4);
        let read_idx = ffi::combo_get_cur_sel(self.read_combo).unwrap_or(0);
        let read_source = if read_idx == 0 {
            None
        } else {
            Some(index_to_lang(read_idx - 1))
        };
        SettingsSnapshot {
            my_lang: index_to_lang(my_idx),
            partner_lang: index_to_lang(partner_idx),
            read_source,
            auto_on_select: ffi::button_get_check(self.auto_check),
            always_on_top: ffi::button_get_check(self.topmost_check),
        }
    }

    fn refresh_preview(&self) {
        let snap = self.snapshot();
        let (read, reply) = format_preview(snap.my_lang, snap.partner_lang, snap.read_source);
        ffi::set_window_text(self.preview_read, &read);
        ffi::set_window_text(self.preview_reply, &reply);
    }

    fn commit_live(&self, on_apply: &Rc<dyn Fn(SettingsSnapshot)>, log: Option<fn(&str)>) {
        let my_idx = ffi::combo_get_cur_sel(self.my_combo).unwrap_or(0);
        let partner_idx = ffi::combo_get_cur_sel(self.partner_combo).unwrap_or(4);
        let read_idx = ffi::combo_get_cur_sel(self.read_combo).unwrap_or(0);
        let snap = self.snapshot();
        crate::emit_log(
            log,
            &format!(
                "settings change my_idx={my_idx} partner_idx={partner_idx} read_idx={read_idx}"
            ),
        );
        if let Err(msg) = validate_settings(&snap) {
            ffi::set_window_text(self.warn_label, msg);
            return;
        }
        ffi::set_window_text(self.warn_label, "");
        on_apply(snap);
    }
}

fn scale(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

#[derive(Clone, Copy)]
struct UiCtx {
    parent: Handle,
    font: Handle,
    dpi: u32,
}

fn add_label(ctx: UiCtx, text: &str, rect: (i32, i32, i32, i32), id: usize) -> Result<Handle, u32> {
    let (x, y, w, h) = rect;
    let ctrl = ffi::create_win_ex(
        0,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE,
        (
            scale(x, ctx.dpi),
            scale(y, ctx.dpi),
            scale(w, ctx.dpi),
            scale(h, ctx.dpi),
        ),
        ctx.parent,
        id,
    )?;
    ffi::set_control_font(ctrl, ctx.font);
    Ok(ctrl)
}

fn add_combo(
    ctx: UiCtx,
    y: i32,
    h: i32,
    id: usize,
    include_auto: bool,
    selected: usize,
) -> Result<Handle, u32> {
    let ctrl = ffi::create_win_ex(
        0,
        "COMBOBOX",
        "",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST | WS_VSCROLL,
        (
            scale(250, ctx.dpi),
            scale(y, ctx.dpi),
            scale(142, ctx.dpi),
            scale(h, ctx.dpi),
        ),
        ctx.parent,
        id,
    )?;
    ffi::set_control_font(ctrl, ctx.font);
    if include_auto {
        ffi::combo_add_string(ctrl, "Tự nhận");
    }
    for &(_, label) in &LANG_OPTIONS {
        ffi::combo_add_string(ctrl, label);
    }
    ffi::combo_set_cur_sel(ctrl, selected);
    Ok(ctrl)
}

fn build_controls(
    hwnd: Handle,
    dpi: u32,
    initial: &SettingsSnapshot,
    icons: (Handle, Handle),
) -> Result<DialogControls, u32> {
    let ctx = UiCtx {
        parent: hwnd,
        font: ffi::default_gui_font(),
        dpi,
    };
    let _ = add_label(ctx, "Ngôn ngữ của tôi:", (16, 13, 228, 20), 0)?;
    let my_combo = add_combo(
        ctx,
        10,
        180,
        IDC_MY_LANG,
        false,
        lang_index(initial.my_lang),
    )?;
    let _ = add_label(
        ctx,
        "Ngôn ngữ đối phương (đích khi trả lời)",
        (16, 43, 228, 20),
        0,
    )?;
    let partner_combo = add_combo(
        ctx,
        40,
        180,
        IDC_PARTNER_LANG,
        false,
        lang_index(initial.partner_lang),
    )?;
    let _ = add_label(ctx, "Nguồn khi đọc (chỉ chiều đọc)", (16, 73, 228, 20), 0)?;
    let read_sel = initial.read_source.map_or(0, |lang| lang_index(lang) + 1);
    let read_combo = add_combo(ctx, 70, 200, IDC_READ_SOURCE, true, read_sel)?;

    let auto_check = ffi::create_win_ex(
        0,
        "BUTTON",
        "Tự động dịch khi bôi đen",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
        (
            scale(16, dpi),
            scale(102, dpi),
            scale(372, dpi),
            scale(19, dpi),
        ),
        hwnd,
        IDC_AUTO,
    )?;
    ffi::set_control_font(auto_check, ctx.font);
    ffi::button_set_check(auto_check, initial.auto_on_select);

    let topmost_check = ffi::create_win_ex(
        0,
        "BUTTON",
        "Luôn nổi trên cùng",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
        (
            scale(16, dpi),
            scale(125, dpi),
            scale(372, dpi),
            scale(19, dpi),
        ),
        hwnd,
        IDC_TOPMOST,
    )?;
    ffi::set_control_font(topmost_check, ctx.font);
    ffi::button_set_check(topmost_check, initial.always_on_top);

    let (read_text, reply_text) =
        format_preview(initial.my_lang, initial.partner_lang, initial.read_source);
    let preview_read = add_label(ctx, &read_text, (16, 152, 372, 17), IDC_PREVIEW_READ)?;
    let preview_reply = add_label(ctx, &reply_text, (16, 170, 372, 17), IDC_PREVIEW_REPLY)?;
    let warn_label = add_label(ctx, "", (16, 190, 372, 17), IDC_WARN)?;

    let close_btn = ffi::create_win_ex(
        0,
        "BUTTON",
        "Đóng",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
        (
            scale(312, dpi),
            scale(216, dpi),
            scale(80, dpi),
            scale(26, dpi),
        ),
        hwnd,
        IDOK as usize,
    )?;
    ffi::set_control_font(close_btn, ctx.font);

    Ok(DialogControls {
        my_combo,
        partner_combo,
        read_combo,
        auto_check,
        topmost_check,
        preview_read,
        preview_reply,
        warn_label,
        icons,
    })
}

fn dispatch_settings(
    controls: &Rc<DialogControls>,
    on_apply: &Rc<dyn Fn(SettingsSnapshot)>,
    log: Option<fn(&str)>,
    hwnd: Handle,
    msg: u32,
    w_param: usize,
) -> Option<isize> {
    match msg {
        WM_COMMAND => {
            let cmd_id = w_param & 0xFFFF;
            let notify = ((w_param >> 16) & 0xFFFF) as u16;
            if matches!(cmd_id, IDC_MY_LANG | IDC_PARTNER_LANG | IDC_READ_SOURCE)
                && notify == CBN_SELCHANGE
            {
                controls.refresh_preview();
                controls.commit_live(on_apply, log);
                return Some(0);
            }
            if cmd_id == IDC_AUTO && notify == BN_CLICKED {
                controls.commit_live(on_apply, log);
                return Some(0);
            }
            if cmd_id == IDC_TOPMOST && notify == BN_CLICKED {
                ffi::set_topmost(hwnd, ffi::button_get_check(controls.topmost_check));
                controls.commit_live(on_apply, log);
                return Some(0);
            }
            if cmd_id == IDOK as usize || cmd_id == IDCANCEL as usize {
                ffi::destroy_window(hwnd);
                return Some(0);
            }
            None
        }
        WM_KEYDOWN if w_param == VK_ESCAPE as usize => {
            ffi::destroy_window(hwnd);
            Some(0)
        }
        WM_CLOSE => {
            ffi::destroy_window(hwnd);
            Some(0)
        }
        WM_DESTROY => {
            ffi::destroy_icon(controls.icons.0);
            ffi::destroy_icon(controls.icons.1);
            ffi::set_active_settings_hwnd(null_mut());
            ffi::set_settings_handler(None);
            Some(0)
        }
        _ => None,
    }
}

pub(crate) fn open_dialog(
    owner: Handle,
    initial: SettingsSnapshot,
    on_apply: Rc<dyn Fn(SettingsSnapshot)>,
    log: Option<fn(&str)>,
) {
    let existing = ffi::active_settings_hwnd();
    if !existing.is_null() && ffi::is_window(existing) {
        ffi::show_window(existing, true);
        ffi::set_foreground_window(existing);
        ffi::set_focus(existing);
        return;
    }
    if ffi::register_window_class(SETTINGS_CLASS, true).is_err() {
        return;
    }
    let dpi = ffi::get_dpi_for_system();
    let width = scale(BASE_WIDTH, dpi);
    let height = scale(BASE_HEIGHT, dpi);
    let pt = ffi::get_cursor_pos();
    let work = ffi::monitor_work_area(pt.0, pt.1);
    let x = work.left + ((work.right - work.left - width) / 2).max(0);
    let y = work.top + ((work.bottom - work.top - height) / 2).max(0);

    let ex_style = if initial.always_on_top {
        WS_EX_TOPMOST
    } else {
        0
    };
    let Ok(hwnd) = ffi::create_win_ex(
        ex_style,
        SETTINGS_CLASS,
        "Cài đặt ngôn ngữ — TranslatorWriter",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        (x, y, width, height),
        owner,
        0,
    ) else {
        return;
    };
    let icons = ffi::apply_window_icon(hwnd);

    let Ok(controls) = build_controls(hwnd, dpi, &initial, icons) else {
        ffi::destroy_icon(icons.0);
        ffi::destroy_icon(icons.1);
        ffi::destroy_window(hwnd);
        return;
    };

    let controls = Rc::new(controls);
    let handler_controls = Rc::clone(&controls);
    ffi::set_settings_handler(Some(Rc::new(move |win, msg, w_param, _l_param| {
        dispatch_settings(&handler_controls, &on_apply, log, win, msg, w_param)
    })));

    ffi::set_active_settings_hwnd(hwnd);
    ffi::show_window(hwnd, true);
    ffi::set_foreground_window(hwnd);
    ffi::set_focus(controls.my_combo);
}

pub(crate) fn close_if_open() {
    let hwnd = ffi::active_settings_hwnd();
    if ffi::is_window(hwnd) {
        ffi::destroy_window(hwnd);
    }
}
