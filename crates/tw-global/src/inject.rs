use crate::ffi::{
    is_key_down, send_key_inputs, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_C, VK_CONTROL,
    VK_INSERT, VK_LMENU, VK_LSHIFT, VK_RMENU, VK_RSHIFT, VK_V,
};

const SCAN_CTRL: u16 = 0x1D;
const SCAN_ALT: u16 = 0x38;
const SCAN_LSHIFT: u16 = 0x2A;
const SCAN_RSHIFT: u16 = 0x36;
const SCAN_C: u16 = 0x2E;
const SCAN_V: u16 = 0x2F;
const SCAN_INSERT: u16 = 0x52;

fn send_ctrl_chord(vk: u16, scan: u16, extra_flags: u32) -> bool {
    let mut events = Vec::with_capacity(8);
    // Nhả Shift trước Ctrl để tránh đổi layout, rồi nhả Alt khi Ctrl đang giữ để không mở menu bar.
    if is_key_down(i32::from(VK_LSHIFT)) {
        events.push((VK_LSHIFT, SCAN_LSHIFT, KEYEVENTF_KEYUP));
    }
    if is_key_down(i32::from(VK_RSHIFT)) {
        events.push((VK_RSHIFT, SCAN_RSHIFT, KEYEVENTF_KEYUP));
    }
    events.push((VK_CONTROL, SCAN_CTRL, 0));
    if is_key_down(i32::from(VK_LMENU)) {
        events.push((VK_LMENU, SCAN_ALT, KEYEVENTF_KEYUP));
    }
    if is_key_down(i32::from(VK_RMENU)) {
        events.push((VK_RMENU, SCAN_ALT, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
    }
    events.push((vk, scan, extra_flags));
    events.push((vk, scan, extra_flags | KEYEVENTF_KEYUP));
    events.push((VK_CONTROL, SCAN_CTRL, KEYEVENTF_KEYUP));
    send_key_inputs(&events)
}

pub fn send_ctrl_c() -> bool {
    send_ctrl_chord(VK_C, SCAN_C, 0)
}

pub fn send_ctrl_insert() -> bool {
    send_ctrl_chord(VK_INSERT, SCAN_INSERT, KEYEVENTF_EXTENDEDKEY)
}

pub fn send_ctrl_v() -> bool {
    send_ctrl_chord(VK_V, SCAN_V, 0)
}
