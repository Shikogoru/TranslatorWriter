use std::ffi::c_void;
use std::ptr::copy_nonoverlapping;

use super::{to_wide, Hwnd, HANDLE};

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(hwnd: HANDLE) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> HANDLE;
    fn SetClipboardData(format: u32, mem: HANDLE) -> HANDLE;
}

#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> HANDLE;
    fn GlobalLock(mem: HANDLE) -> *mut c_void;
    fn GlobalUnlock(mem: HANDLE) -> i32;
    fn GlobalFree(mem: HANDLE) -> HANDLE;
}

pub fn get_clipboard_text(hwnd: Hwnd) -> Option<String> {
    // SAFETY: Mở clipboard thuộc hwnd, khoá HGLOBAL CF_UNICODETEXT, rồi luôn đóng clipboard.
    unsafe {
        if OpenClipboard(hwnd.0) == 0 {
            return None;
        }
        let result = (|| {
            let hmem = GetClipboardData(CF_UNICODETEXT);
            if hmem.is_null() {
                return None;
            }
            let ptr = GlobalLock(hmem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            GlobalUnlock(hmem);
            Some(text.replace("\r\n", "\n").replace('\r', "\n"))
        })();
        CloseClipboard();
        result
    }
}

pub fn set_clipboard_text(hwnd: Hwnd, text: &str) -> bool {
    let normalized = text.replace('\n', "\r\n");
    let wide = to_wide(&normalized);
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    // SAFETY: Cấp phát GMEM_MOVEABLE cho CF_UNICODETEXT; giải phóng nếu SetClipboardData thất bại.
    unsafe {
        if OpenClipboard(hwnd.0) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        if !ok {
            GlobalFree(hmem);
        }
        CloseClipboard();
        ok
    }
}
