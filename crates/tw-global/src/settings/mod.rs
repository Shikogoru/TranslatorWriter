mod layout;

use std::ptr::null_mut;
use std::rc::Rc;

use tw_core::Language;

use crate::ffi::{
    self, Handle, BN_CLICKED, CBN_SELCHANGE, IDCANCEL, IDOK, VK_ESCAPE, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WM_KEYDOWN, WS_CAPTION, WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU,
};

const SETTINGS_CLASS: &str = "TranslatorWriterSettings";

pub const BAR_FONT_PT_MIN: u32 = 8;
pub const BAR_FONT_PT_MAX: u32 = 16;

const IDC_MY_LANG: usize = 1001;
const IDC_PARTNER_LANG: usize = 1002;
const IDC_READ_SOURCE: usize = 1003;
const IDC_AUTO: usize = 1004;
const IDC_PREVIEW_READ: usize = 1005;
const IDC_PREVIEW_REPLY: usize = 1006;
const IDC_TOPMOST: usize = 1007;
const IDC_WARN: usize = 1008;
const IDC_AUTOSTART: usize = 1009;
const IDC_FALLBACK: usize = 1010;
const IDC_BAR_FONT_PT: usize = 1011;

const BASE_WIDTH: i32 = 460;
const BASE_HEIGHT: i32 = 440;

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
    pub autostart: bool,
    pub fallback_enabled: bool,
    pub bar_font_pt: u32,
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
    if !(BAR_FONT_PT_MIN..=BAR_FONT_PT_MAX).contains(&snap.bar_font_pt) {
        return Err("Cỡ chữ thanh phải từ 8 đến 16");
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

#[derive(Clone, Copy)]
pub(super) struct UiFonts {
    normal: Handle,
    bold: Handle,
    small: Handle,
}

impl UiFonts {
    fn new(dpi: u32) -> Self {
        Self {
            normal: ffi::create_ui_font(dpi, 9, false),
            bold: ffi::create_ui_font(dpi, 9, true),
            small: ffi::create_ui_font(dpi, 8, false),
        }
    }

    fn normal_or_default(&self) -> Handle {
        if self.normal.is_null() {
            ffi::default_gui_font()
        } else {
            self.normal
        }
    }

    fn bold_or_default(&self) -> Handle {
        if self.bold.is_null() {
            self.normal_or_default()
        } else {
            self.bold
        }
    }

    fn small_or_default(&self) -> Handle {
        if self.small.is_null() {
            self.normal_or_default()
        } else {
            self.small
        }
    }

    fn destroy(&mut self) {
        ffi::delete_gdi_object(self.normal);
        ffi::delete_gdi_object(self.bold);
        ffi::delete_gdi_object(self.small);
        self.normal = null_mut();
        self.bold = null_mut();
        self.small = null_mut();
    }
}

pub(super) struct DialogControls {
    my_combo: Handle,
    partner_combo: Handle,
    read_combo: Handle,
    auto_check: Handle,
    topmost_check: Handle,
    autostart_check: Handle,
    fallback_check: Handle,
    bar_font_combo: Handle,
    preview_read: Handle,
    preview_reply: Handle,
    warn_label: Handle,
    initial_fallback: bool,
    icons: (Handle, Handle),
    fonts: UiFonts,
}

impl DialogControls {
    fn snapshot(&self) -> SettingsSnapshot {
        let my_idx = ffi::combo_get_cur_sel(self.my_combo).unwrap_or(0);
        let partner_idx = ffi::combo_get_cur_sel(self.partner_combo).unwrap_or(4);
        let read_idx = ffi::combo_get_cur_sel(self.read_combo).unwrap_or(0);
        let pt_idx = ffi::combo_get_cur_sel(self.bar_font_combo).unwrap_or(4);
        let read_source = if read_idx == 0 {
            None
        } else {
            Some(index_to_lang(read_idx - 1))
        };
        let bar_font_pt = (BAR_FONT_PT_MIN + pt_idx as u32).clamp(BAR_FONT_PT_MIN, BAR_FONT_PT_MAX);
        SettingsSnapshot {
            my_lang: index_to_lang(my_idx),
            partner_lang: index_to_lang(partner_idx),
            read_source,
            auto_on_select: ffi::button_get_check(self.auto_check),
            always_on_top: ffi::button_get_check(self.topmost_check),
            autostart: ffi::button_get_check(self.autostart_check),
            fallback_enabled: ffi::button_get_check(self.fallback_check),
            bar_font_pt,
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
                "settings change my_idx={my_idx} partner_idx={partner_idx} read_idx={read_idx} bar_pt={}",
                snap.bar_font_pt
            ),
        );
        if let Err(msg) = validate_settings(&snap) {
            ffi::set_window_text(self.warn_label, msg);
            return;
        }
        let warn = if snap.fallback_enabled != self.initial_fallback {
            "Có hiệu lực sau khi khởi động lại"
        } else {
            ""
        };
        ffi::set_window_text(self.warn_label, warn);
        on_apply(snap);
    }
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
            if cmd_id == IDC_BAR_FONT_PT && notify == CBN_SELCHANGE {
                controls.commit_live(on_apply, log);
                return Some(0);
            }
            if matches!(cmd_id, IDC_AUTO | IDC_AUTOSTART | IDC_FALLBACK) && notify == BN_CLICKED {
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
            let mut fonts = controls.fonts;
            fonts.destroy();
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
    if let Err(code) = ffi::register_window_class(SETTINGS_CLASS, true) {
        crate::emit_log(log, &format!("settings register class failed code={code}"));
        return;
    }
    let dpi = ffi::get_dpi_for_system();
    let width = layout::scale(BASE_WIDTH, dpi);
    let height = layout::scale(BASE_HEIGHT, dpi);
    let pt = ffi::get_cursor_pos();
    let work = ffi::monitor_work_area(pt.0, pt.1);
    let x = work.left + ((work.right - work.left - width) / 2).max(0);
    let y = work.top + ((work.bottom - work.top - height) / 2).max(0);

    let ex_style = if initial.always_on_top {
        WS_EX_TOPMOST
    } else {
        0
    };
    let hwnd = match ffi::create_win_ex(
        ex_style,
        SETTINGS_CLASS,
        "Cài đặt — TranslatorWriter",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        (x, y, width, height),
        owner,
        0,
    ) {
        Ok(h) => h,
        Err(code) => {
            crate::emit_log(log, &format!("settings create window failed code={code}"));
            return;
        }
    };
    let icons = ffi::apply_window_icon(hwnd);
    let mut fonts = UiFonts::new(dpi);

    let controls = match layout::build_controls(hwnd, dpi, &initial, icons, fonts) {
        Ok(c) => c,
        Err(code) => {
            crate::emit_log(log, &format!("settings build controls failed code={code}"));
            fonts.destroy();
            ffi::destroy_icon(icons.0);
            ffi::destroy_icon(icons.1);
            ffi::destroy_window(hwnd);
            return;
        }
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
