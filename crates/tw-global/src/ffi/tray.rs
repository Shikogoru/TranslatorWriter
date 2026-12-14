use std::ptr::{null, null_mut};

use tw_ui_win::Rect;

use super::monitor::get_cursor_pos;
use super::window::{post_message, send_msg, set_foreground_window};
use super::{
    to_wide, Handle, Lpcwstr, ICON_BIG, ICON_SMALL, IDI_APPLICATION, IMAGE_ICON, LR_LOADFROMFILE,
    WM_SETICON,
};

const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 0x0001;
const NIF_ICON: u32 = 0x0002;
const NIF_TIP: u32 = 0x0004;
const MF_STRING: u32 = 0x0000_0000;
const MF_CHECKED: u32 = 0x0000_0008;
const MF_UNCHECKED: u32 = 0x0000_0000;
const MF_POPUP: u32 = 0x0000_0010;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_LEFTALIGN: u32 = 0x0000;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const TPM_RIGHTBUTTON: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: Handle,
    id: u32,
    flags: u32,
    callback_message: u32,
    icon: Handle,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid_item: Guid,
    balloon_icon: Handle,
}

#[link(name = "user32")]
extern "system" {
    fn LoadIconW(instance: Handle, name: usize) -> Handle;
    fn LoadImageW(
        inst: Handle,
        name: Lpcwstr,
        img_type: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, item: Lpcwstr) -> i32;
    fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Handle,
        rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *const NotifyIconDataW) -> i32;
}

pub fn destroy_icon(icon: Handle) {
    if !icon.is_null() {
        // SAFETY: icon là HICON do LoadImageW tạo riêng khi nạp từ file.
        unsafe { DestroyIcon(icon) };
    }
}

fn load_exe_icon(size: i32) -> (Handle, bool) {
    if let Some(ico_path) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("icon.ico")))
    {
        if ico_path.is_file() {
            let wide = to_wide(&ico_path.to_string_lossy());
            // SAFETY: LoadImageW đọc file icon.ico tại đường dẫn UTF-16 hợp lệ.
            let h = unsafe {
                LoadImageW(
                    null_mut(),
                    wide.as_ptr(),
                    IMAGE_ICON,
                    size,
                    size,
                    LR_LOADFROMFILE,
                )
            };
            if !h.is_null() {
                return (h, true);
            }
        }
    }
    // SAFETY: Fallback icon hệ thống dùng chung (không cần DestroyIcon).
    (unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }, false)
}

pub fn apply_window_icon(hwnd: Handle) -> (Handle, Handle) {
    let (small, own_small) = load_exe_icon(16);
    let (big, own_big) = load_exe_icon(32);
    if !small.is_null() {
        send_msg(hwnd, WM_SETICON, ICON_SMALL, small as isize);
    }
    if !big.is_null() {
        send_msg(hwnd, WM_SETICON, ICON_BIG, big as isize);
    }
    (
        if own_small { small } else { null_mut() },
        if own_big { big } else { null_mut() },
    )
}

pub fn tray_add(hwnd: Handle, id: u32, callback_msg: u32, tooltip: &str) -> (bool, Option<Handle>) {
    let (icon, owned) = load_exe_icon(16);
    // SAFETY: NotifyIconDataW khởi tạo zero với cb_size đúng chuẩn; tip tối đa 127 UTF-16 + NUL.
    let ok = unsafe {
        let mut data: NotifyIconDataW = std::mem::zeroed();
        data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        data.hwnd = hwnd;
        data.id = id;
        data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.callback_message = callback_msg;
        data.icon = icon;
        for (dst, ch) in data.tip[..127].iter_mut().zip(tooltip.encode_utf16()) {
            *dst = ch;
        }
        Shell_NotifyIconW(NIM_ADD, &data) != 0
    };
    (ok, if owned { Some(icon) } else { None })
}

pub fn tray_remove(hwnd: Handle, id: u32) {
    // SAFETY: Gỡ biểu tượng tray gắn với (hwnd, id) khi thoát.
    unsafe {
        let mut data: NotifyIconDataW = std::mem::zeroed();
        data.cb_size = std::mem::size_of::<NotifyIconDataW>() as u32;
        data.hwnd = hwnd;
        data.id = id;
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

pub struct TrayMenuSpec {
    pub auto_enabled: bool,
    pub partner_idx: usize,
    pub read_id: usize,
    pub auto_id: usize,
    pub partner_base_id: usize,
    pub settings_id: usize,
    pub about_id: usize,
    pub quit_id: usize,
}

pub fn show_tray_popup_menu(hwnd: Handle, spec: &TrayMenuSpec) {
    // SAFETY: Tạo HMENU popup + submenu ngôn ngữ đối phương, đặt foreground rồi đóng menu sạch theo chuẩn tray Win32.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let sub = CreatePopupMenu();
        let lbl_read = to_wide("Dịch vùng chọn\tCtrl+Alt+Space");
        let lbl_auto = to_wide("Tự động khi bôi đen");
        let lbl_partner = to_wide("Ngôn ngữ đối phương");
        let lbl_settings = to_wide("Cài đặt…");
        let lbl_about = to_wide("Giới thiệu…");
        let lbl_quit = to_wide("Thoát\tCtrl+Alt+Q");
        let partner_labels = [
            "Việt (vi)",
            "Anh (en)",
            "Trung (zh-CN)",
            "Nhật (ja)",
            "Hàn (ko)",
        ];
        AppendMenuW(menu, MF_STRING, spec.read_id, lbl_read.as_ptr());
        let auto_flags = MF_STRING
            | if spec.auto_enabled {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
        AppendMenuW(menu, auto_flags, spec.auto_id, lbl_auto.as_ptr());
        if !sub.is_null() {
            for (idx, label) in partner_labels.iter().enumerate() {
                let item_w = to_wide(label);
                let flags = MF_STRING
                    | if idx == spec.partner_idx {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    };
                AppendMenuW(sub, flags, spec.partner_base_id + idx, item_w.as_ptr());
            }
            if AppendMenuW(menu, MF_POPUP, sub as usize, lbl_partner.as_ptr()) == 0 {
                DestroyMenu(sub);
            }
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, spec.settings_id, lbl_settings.as_ptr());
        AppendMenuW(menu, MF_STRING, spec.about_id, lbl_about.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, spec.quit_id, lbl_quit.as_ptr());

        set_foreground_window(hwnd);
        let (x, y) = get_cursor_pos();
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            hwnd,
            null(),
        );
        post_message(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}
