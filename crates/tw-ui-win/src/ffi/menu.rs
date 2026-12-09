use super::{to_wide, Hwnd, HANDLE, LPCWSTR};

const MF_STRING: u32 = 0x0000;
const MF_POPUP: u32 = 0x0010;
const MF_BYCOMMAND: u32 = 0x0000;
const MF_UNCHECKED: u32 = 0x0000;
const MF_CHECKED: u32 = 0x0008;

#[derive(Clone, Copy)]
pub struct Hmenu(HANDLE);

#[link(name = "user32")]
extern "system" {
    fn CreateMenu() -> HANDLE;
    fn CreatePopupMenu() -> HANDLE;
    fn AppendMenuW(menu: HANDLE, flags: u32, id_new_item: usize, new_item: LPCWSTR) -> i32;
    fn SetMenu(hwnd: HANDLE, menu: HANDLE) -> i32;
    fn CheckMenuItem(menu: HANDLE, id_check_item: u32, check: u32) -> u32;
    fn DrawMenuBar(hwnd: HANDLE) -> i32;
    fn DestroyMenu(menu: HANDLE) -> i32;
}

pub fn create_menu_bar() -> Option<Hmenu> {
    // SAFETY: CreateMenu không nhận con trỏ và trả về HMENU hợp lệ hoặc null.
    let h = unsafe { CreateMenu() };
    (!h.is_null()).then_some(Hmenu(h))
}

pub fn create_popup_menu() -> Option<Hmenu> {
    // SAFETY: CreatePopupMenu trả về HMENU popup hợp lệ hoặc null.
    let h = unsafe { CreatePopupMenu() };
    (!h.is_null()).then_some(Hmenu(h))
}

pub fn append_menu_item(menu: Hmenu, id: u32, label: &str) -> bool {
    let label_w = to_wide(label);
    // SAFETY: label_w kết thúc NUL và AppendMenuW sao chép chuỗi vào menu.
    unsafe { AppendMenuW(menu.0, MF_STRING, id as usize, label_w.as_ptr()) != 0 }
}

pub fn append_submenu(parent: Hmenu, child: Hmenu, label: &str) -> bool {
    let label_w = to_wide(label);
    // SAFETY: MF_POPUP truyền HMENU con qua usize theo đặc tả Win32 AppendMenuW.
    unsafe { AppendMenuW(parent.0, MF_POPUP, child.0 as usize, label_w.as_ptr()) != 0 }
}

pub fn set_menu(hwnd: Hwnd, menu: Hmenu) -> bool {
    // SAFETY: Gắn menu bar vào cửa sổ top-level hwnd.
    unsafe { SetMenu(hwnd.0, menu.0) != 0 }
}

pub fn check_menu_item(menu: Hmenu, id: u32, checked: bool) {
    let flags = MF_BYCOMMAND | if checked { MF_CHECKED } else { MF_UNCHECKED };
    // SAFETY: Cập nhật dấu check cho mục menu có command id.
    unsafe { CheckMenuItem(menu.0, id, flags) };
}

pub fn draw_menu_bar(hwnd: Hwnd) {
    // SAFETY: Vẽ lại menu bar sau khi thay đổi trạng thái check.
    unsafe { DrawMenuBar(hwnd.0) };
}

pub fn destroy_menu(menu: Hmenu) {
    // SAFETY: Giải phóng HMENU chưa gắn vào cửa sổ nếu khởi tạo dở.
    unsafe { DestroyMenu(menu.0) };
}
