use std::ffi::c_void;
use std::time::Duration;

use super::{to_wide, Handle};

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

#[link(name = "user32")]
extern "system" {
    fn GetClipboardSequenceNumber() -> u32;
    fn OpenClipboard(hwnd_new_owner: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Handle;
    fn SetClipboardData(format: u32, mem: Handle) -> Handle;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(mem: Handle) -> *mut c_void;
    fn GlobalUnlock(mem: Handle) -> i32;
    fn GlobalFree(mem: Handle) -> Handle;
}

pub enum ClipboardRead {
    Text(Option<String>),
    Busy,
}

pub fn get_clipboard_sequence_number() -> u32 {
    // SAFETY: GetClipboardSequenceNumber không cần mở clipboard.
    unsafe { GetClipboardSequenceNumber() }
}

fn open_clipboard_retry(owner: Handle, attempts: usize, delay_ms: u64) -> bool {
    for attempt in 0..attempts {
        // SAFETY: Thử mở clipboard gắn owner để tránh đụng app khác vừa ghi xong.
        if unsafe { OpenClipboard(owner) } != 0 {
            return true;
        }
        if attempt + 1 < attempts {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
    }
    false
}

fn try_get_clipboard_text_retry(owner: Handle, attempts: usize, delay_ms: u64) -> ClipboardRead {
    if !open_clipboard_retry(owner, attempts, delay_ms) {
        return ClipboardRead::Busy;
    }
    let mut result = None;
    // SAFETY: Clipboard đang mở; GlobalLock trả con trỏ UTF-16 kết thúc bằng NUL tới tối đa 1M phần tử.
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 1_000_000 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                result = Some(String::from_utf16_lossy(slice));
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
    }
    ClipboardRead::Text(result)
}

pub fn try_get_clipboard_text(owner: Handle) -> ClipboardRead {
    try_get_clipboard_text_retry(owner, 3, 2)
}

pub fn save_clipboard_text(owner: Handle) -> ClipboardRead {
    try_get_clipboard_text_retry(owner, 5, 4)
}

pub fn set_clipboard_text(owner: Handle, text: &str) -> bool {
    let wide = to_wide(text);
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    // SAFETY: Cấp phát MOVEABLE, chép UTF-16 vào và chuyển quyền cho clipboard nếu thành công.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if mem.is_null() {
            return false;
        }
        let dst = GlobalLock(mem) as *mut u16;
        if dst.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(mem);
        if !open_clipboard_retry(owner, 5, 4) {
            GlobalFree(mem);
            return false;
        }
        EmptyClipboard();
        let ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
        if !ok {
            GlobalFree(mem);
        }
        CloseClipboard();
        ok
    }
}

pub fn empty_clipboard(owner: Handle) {
    if !open_clipboard_retry(owner, 5, 4) {
        return;
    }
    // SAFETY: Clipboard đang mở; làm rỗng rồi đóng lại ngay.
    unsafe {
        EmptyClipboard();
        CloseClipboard();
    }
}
