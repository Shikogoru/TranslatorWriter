
use std::path::PathBuf;
use std::ptr::null_mut;
use std::rc::Rc;

use crate::ffi::{
    self, Handle, BN_CLICKED, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, IDCANCEL, IDOK, VK_ESCAPE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_KEYDOWN, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE,
};

pub use crate::ffi::explorer_command;

const ABOUT_CLASS: &str = "TranslatorWriterAbout";
const IDC_OPEN_DIR: usize = 1101;
const VK_RETURN: usize = 0x0D;
const BASE_WIDTH: i32 = 420;
const BASE_HEIGHT: i32 = 270;

pub fn about_lines() -> [String; 6] {
    [
        "TranslatorWriter".to_string(),
        format!("Phiên bản {}", env!("CARGO_PKG_VERSION")),
        "Tác giả: SHIKOGORU".to_string(),
        "GitHub: github.com/Shikogoru/TranslatorWriter".to_string(),
        "Cấu hình: %APPDATA%\\TranslatorWriter\\config.ini".to_string(),
        "Log: %APPDATA%\\TranslatorWriter\\logs".to_string(),
    ]
}

fn scale(v: i32, dpi: u32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

fn add_static(
    parent: Handle,
    font: Handle,
    dpi: u32,
    text: &str,
    rect: (i32, i32, i32, i32),
) -> Result<(), u32> {
    let ctrl = ffi::create_win_ex(
        0,
        "STATIC",
        text,
        WS_CHILD | WS_VISIBLE,
        (
            scale(rect.0, dpi),
            scale(rect.1, dpi),
            scale(rect.2, dpi),
            scale(rect.3, dpi),
        ),
        parent,
        0,
    )?;
    ffi::set_control_font(ctrl, font);
    Ok(())
}

fn add_button(
    parent: Handle,
    font: Handle,
    dpi: u32,
    text: &str,
    rect: (i32, i32, i32, i32),
    id: usize,
    is_default: bool,
) -> Result<Handle, u32> {
    let style = WS_CHILD
        | WS_VISIBLE
        | WS_TABSTOP
        | if is_default {
            BS_DEFPUSHBUTTON
        } else {
            BS_PUSHBUTTON
        };
    let ctrl = ffi::create_win_ex(
        0,
        "BUTTON",
        text,
        style,
        (
            scale(rect.0, dpi),
            scale(rect.1, dpi),
            scale(rect.2, dpi),
            scale(rect.3, dpi),
        ),
        parent,
        id,
    )?;
    ffi::set_control_font(ctrl, font);
    Ok(ctrl)
}

fn build_controls(parent: Handle, dpi: u32) -> Result<Handle, u32> {
    let font = ffi::default_gui_font();
    for (idx, line) in about_lines().iter().enumerate() {
        let y = 18 + (idx as i32) * 26;
        add_static(parent, font, dpi, line, (20, y, 376, 20))?;
    }
    add_button(
        parent,
        font,
        dpi,
        "Mở thư mục",
        (188, 192, 104, 28),
        IDC_OPEN_DIR,
        false,
    )?;
    add_button(
        parent,
        font,
        dpi,
        "Đóng",
        (304, 192, 92, 28),
        IDOK as usize,
        true,
    )
}

fn dispatch_about(
    config_dir: &str,
    log: Option<fn(&str)>,
    hwnd: Handle,
    msg: u32,
    w_param: usize,
) -> Option<isize> {
    match msg {
        WM_COMMAND => {
            let cmd_id = w_param & 0xFFFF;
            let notify = ((w_param >> 16) & 0xFFFF) as u16;
            if cmd_id == IDC_OPEN_DIR && notify == BN_CLICKED {
                let ok = ffi::open_in_explorer(config_dir);
                crate::emit_log(log, &format!("about open dir ok={ok}"));
                return Some(0);
            }
            if cmd_id == IDOK as usize || cmd_id == IDCANCEL as usize {
                ffi::destroy_window(hwnd);
                return Some(0);
            }
            None
        }
        WM_KEYDOWN if w_param == VK_ESCAPE as usize || w_param == VK_RETURN => {
            ffi::destroy_window(hwnd);
            Some(0)
        }
        WM_CLOSE => {
            ffi::destroy_window(hwnd);
            Some(0)
        }
        WM_DESTROY => {
            ffi::set_active_about_hwnd(null_mut());
            ffi::set_about_handler(None);
            Some(0)
        }
        _ => None,
    }
}

pub(crate) fn open_dialog(owner: Handle, config_dir: PathBuf, log: Option<fn(&str)>) {
    let existing = ffi::active_about_hwnd();
    if !existing.is_null() && ffi::is_window(existing) {
        ffi::show_window(existing, true);
        ffi::set_foreground_window(existing);
        ffi::set_focus(existing);
        return;
    }
    if let Err(code) = ffi::register_about_class(ABOUT_CLASS) {
        crate::emit_log(log, &format!("about register class failed code={code}"));
        return;
    }
    let pt = ffi::get_cursor_pos();
    let dpi = ffi::get_dpi_for_point(pt.0, pt.1);
    let width = scale(BASE_WIDTH, dpi);
    let height = scale(BASE_HEIGHT, dpi);
    let work = ffi::monitor_work_area(pt.0, pt.1);
    let x = work.left + ((work.right - work.left - width) / 2).max(0);
    let y = work.top + ((work.bottom - work.top - height) / 2).max(0);

    let hwnd = match ffi::create_win_ex(
        0,
        ABOUT_CLASS,
        "Giới thiệu — TranslatorWriter",
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
        (x, y, width, height),
        owner,
        0,
    ) {
        Ok(h) => h,
        Err(code) => {
            crate::emit_log(log, &format!("about create window failed code={code}"));
            return;
        }
    };

    let close_btn = match build_controls(hwnd, dpi) {
        Ok(btn) => btn,
        Err(code) => {
            crate::emit_log(log, &format!("about build controls failed code={code}"));
            ffi::destroy_window(hwnd);
            return;
        }
    };

    let dir_str = config_dir.to_string_lossy().into_owned();
    ffi::set_about_handler(Some(Rc::new(move |win, msg, w_param, _l_param| {
        dispatch_about(&dir_str, log, win, msg, w_param)
    })));
    ffi::set_active_about_hwnd(hwnd);
    ffi::show_window(hwnd, true);
    ffi::set_foreground_window(hwnd);
    ffi::set_focus(close_btn);
}

pub(crate) fn close_if_open() {
    let hwnd = ffi::active_about_hwnd();
    if ffi::is_window(hwnd) {
        ffi::destroy_window(hwnd);
    }
}
