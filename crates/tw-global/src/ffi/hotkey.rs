use super::{last_error, Handle};

const MOD_NOREPEAT: u32 = 0x4000;

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: Handle, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: Handle, id: i32) -> i32;
}

pub fn register_hotkey(hwnd: Handle, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
    // SAFETY: Đăng ký phím tắt toàn cục trên hwnd hợp lệ.
    let ok = unsafe { RegisterHotKey(hwnd, id, mods | MOD_NOREPEAT, vk) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn unregister_hotkey(hwnd: Handle, id: i32) {
    // SAFETY: Huỷ phím tắt đã đăng ký với id tương ứng trên hwnd.
    unsafe { UnregisterHotKey(hwnd, id) };
}
