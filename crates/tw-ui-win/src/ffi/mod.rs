mod clipboard;
mod dialog;
mod font;
mod gdi;
mod menu;
mod window;

use std::ffi::c_void;

pub use clipboard::{get_clipboard_text, set_clipboard_text};
pub use dialog::{
    ask_save_changes, ask_yes_no, open_file_dialog, save_file_dialog, show_error_box, show_info_box,
};
pub use font::{create_font, font_face_matches, has_glyph, text_metrics, text_width};
pub use gdi::{begin_paint, create_memory_dc, draw_solid_rect, draw_text, fill_rect, screen_dc};
pub use menu::{
    append_menu_item, append_submenu, check_menu_item, create_menu_bar, create_popup_menu,
    destroy_menu, draw_menu_bar, set_menu, Hmenu,
};
pub use window::{
    apply_window_icon, clear_bar_handler, clear_handler, client_rect, client_to_screen,
    create_popup_window, create_window, destroy_icon, destroy_window, enable_dpi_awareness,
    hide_window, install_bar_handler, install_handler, invalidate_rect, is_key_down, kill_timer,
    monitor_work_area, post_message, post_quit, register_bar_class, register_hotkey,
    register_window_class, release_capture, run_message_loop, set_capture, set_focus,
    set_layered_alpha, set_timer, set_topmost, set_window_pos, set_window_text, show_and_focus,
    show_no_activate, track_mouse_leave, unregister_hotkey, window_dpi,
};

#[allow(clippy::upper_case_acronyms)]
pub type HANDLE = *mut c_void;
#[allow(clippy::upper_case_acronyms)]
pub type LPCWSTR = *const u16;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_MOVE: u32 = 0x0003;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETFOCUS: u32 = 0x0007;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const MA_NOACTIVATE: isize = 3;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_CHAR: u32 = 0x0102;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSCHAR: u32 = 0x0106;
pub const WM_IME_STARTCOMPOSITION: u32 = 0x010D;
pub const WM_IME_ENDCOMPOSITION: u32 = 0x010E;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_HOTKEY: u32 = 0x0312;
pub const WM_APP: u32 = 0x8000;

pub const VK_BACK: usize = 0x08;
pub const VK_TAB: usize = 0x09;
pub const VK_RETURN: usize = 0x0D;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_SPACE: usize = 0x20;
pub const VK_END: usize = 0x23;
pub const VK_HOME: usize = 0x24;
pub const VK_LEFT: usize = 0x25;
pub const VK_UP: usize = 0x26;
pub const VK_RIGHT: usize = 0x27;
pub const VK_DOWN: usize = 0x28;
pub const VK_DELETE: usize = 0x2E;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Size {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
pub(super) struct PaintStruct {
    pub hdc: HANDLE,
    pub erase: i32,
    pub rc_paint: Rect,
    pub restore: i32,
    pub inc_update: i32,
    pub rgb_reserved: [u8; 32],
}

pub type MsgHandler = Box<dyn FnMut(Hwnd, u32, usize, isize) -> Option<isize>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hwnd(pub(super) HANDLE);

pub struct FontHandle(pub(super) HANDLE);
pub struct ScreenDc(pub(super) HANDLE);

pub struct PaintDc {
    pub(super) hwnd: Hwnd,
    pub(super) ps: PaintStruct,
    pub(super) hdc: HANDLE,
}

pub struct MemoryDc {
    pub(super) hdc: HANDLE,
    pub(super) bmp: HANDLE,
    pub(super) old_bmp: HANDLE,
    pub(super) width: i32,
    pub(super) height: i32,
}

pub enum SaveChoice {
    Yes,
    No,
    Cancel,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

pub(super) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn wide_to_string_lossy(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(buf.get(..len).unwrap_or(&[]))
}

pub(super) fn last_error() -> u32 {
    // SAFETY: GetLastError đọc mã lỗi thread-local từ kernel32.
    unsafe { GetLastError() }
}
