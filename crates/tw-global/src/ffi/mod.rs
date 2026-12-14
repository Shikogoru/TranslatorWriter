mod clipboard;
mod font;
mod hooks;
mod hotkey;
mod input;
mod monitor;
mod process;
mod registry;
mod tray;
mod window;

use std::ffi::c_void;
use std::rc::Rc;

pub use clipboard::{
    empty_clipboard, get_clipboard_sequence_number, save_clipboard_text, set_clipboard_text,
    try_get_clipboard_text, ClipboardRead,
};
pub use font::{create_ui_font, delete_gdi_object};
pub use hooks::{
    install_keyboard_hook, install_mouse_hook, uninstall_keyboard_hook, uninstall_mouse_hook,
};
pub use hotkey::{register_hotkey, unregister_hotkey};
pub use input::{is_key_down, send_key_inputs};
pub use monitor::{
    enable_dpi_awareness, get_cursor_pos, get_dpi_for_point, get_dpi_for_system, monitor_work_area,
    monitor_work_area_exact,
};
pub use process::{explorer_command, open_in_explorer};
pub use registry::{current_exe_path, reg_delete_hkcu_value, reg_query_hkcu_sz, reg_set_hkcu_sz};
pub use tray::{
    apply_window_icon, destroy_icon, show_tray_popup_menu, tray_add, tray_remove, TrayMenuSpec,
};
pub use window::{
    active_about_hwnd, active_settings_hwnd, button_get_check, button_set_check, combo_add_string,
    combo_get_cur_sel, combo_set_cur_sel, create_win_ex, default_gui_font, destroy_window,
    find_own_window_rect, get_class_name, get_foreground_window, is_window, kill_timer, post_quit,
    register_about_class, register_window_class, run_message_loop, set_about_handler,
    set_active_about_hwnd, set_active_settings_hwnd, set_control_font, set_focus,
    set_foreground_window, set_host_handler, set_settings_handler, set_timer, set_topmost,
    set_window_text, show_window,
};

pub type Handle = *mut c_void;
pub(super) type Lpcwstr = *const u16;
pub(super) type WndProc = extern "system" fn(Handle, u32, usize, isize) -> isize;
pub(super) type HookProc = extern "system" fn(i32, usize, isize) -> isize;
pub type HostMsgHandler = Rc<dyn Fn(Handle, u32, usize, isize) -> Option<isize>>;
pub type KeyHookDecider = fn(u32, bool) -> Option<(usize, isize)>;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub(super) const WM_SETFONT: u32 = 0x0030;
pub const WM_CONTEXTMENU: u32 = 0x007B;
pub(super) const WM_SETICON: u32 = 0x0080;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_APP: u32 = 0x8000;

pub const VK_TAB: u32 = 0x09;
pub const VK_RETURN: u32 = 0x0D;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_1: u32 = 0x31;
pub const VK_9: u32 = 0x39;

pub const VK_SHIFT: i32 = 0x10;
pub(super) const VK_MENU: i32 = 0x12;
pub(super) const VK_LWIN: i32 = 0x5B;
pub(super) const VK_RWIN: i32 = 0x5C;
pub const VK_LSHIFT: u16 = 0xA0;
pub const VK_RSHIFT: u16 = 0xA1;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_LMENU: u16 = 0xA4;
pub const VK_RMENU: u16 = 0xA5;
pub const VK_INSERT: u16 = 0x2D;
pub const VK_C: u16 = 0x43;
pub const VK_V: u16 = 0x56;

pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const CBS_DROPDOWNLIST: u32 = 0x0003;
pub const BS_PUSHBUTTON: u32 = 0x0000;
pub const BS_DEFPUSHBUTTON: u32 = 0x0001;
pub const BS_AUTOCHECKBOX: u32 = 0x0003;
pub const BN_CLICKED: u16 = 0;
pub const CBN_SELCHANGE: u16 = 1;
pub const IDOK: u32 = 1;
pub const IDCANCEL: u32 = 2;

pub(super) const COLOR_BTNFACE_PLUS_1: usize = 16;
pub(super) const IDC_ARROW: usize = 32512;
pub(super) const IDI_APPLICATION: usize = 32512;
pub(super) const IMAGE_ICON: u32 = 1;
pub(super) const LR_LOADFROMFILE: u32 = 0x0010;
pub(super) const ICON_SMALL: usize = 0;
pub(super) const ICON_BIG: usize = 1;
pub(super) const DEFAULT_GUI_FONT: i32 = 17;
pub(super) const CB_ADDSTRING: u32 = 0x0143;
pub(super) const CB_GETCURSEL: u32 = 0x0147;
pub(super) const CB_SETCURSEL: u32 = 0x014E;
pub(super) const BM_GETCHECK: u32 = 0x00F0;
pub(super) const BM_SETCHECK: u32 = 0x00F1;
pub(super) const BST_UNCHECKED: usize = 0;
pub(super) const BST_CHECKED: usize = 1;
pub(super) const SW_HIDE: i32 = 0;
pub(super) const SW_SHOW: i32 = 5;
pub(super) const HWND_TOPMOST: isize = -1;
pub(super) const HWND_NOTOPMOST: isize = -2;
pub(super) const SWP_NOSIZE: u32 = 0x0001;
pub(super) const SWP_NOMOVE: u32 = 0x0002;
pub(super) const SWP_NOACTIVATE: u32 = 0x0010;
pub(super) const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;

pub const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
pub const KEYEVENTF_KEYUP: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Point {
    pub x: i32,
    pub y: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: Lpcwstr) -> Handle;
    fn GetCurrentProcessId() -> u32;
    fn GetLastError() -> u32;
}

pub(super) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn last_error() -> u32 {
    // SAFETY: GetLastError đọc mã lỗi thread-local từ kernel32.
    unsafe { GetLastError() }
}

pub(super) fn module_handle() -> Handle {
    // SAFETY: Truyền null trả HMODULE của tiến trình hiện tại.
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

pub(super) fn current_process_id() -> u32 {
    // SAFETY: GetCurrentProcessId luôn an toàn và không nhận tham số.
    unsafe { GetCurrentProcessId() }
}
