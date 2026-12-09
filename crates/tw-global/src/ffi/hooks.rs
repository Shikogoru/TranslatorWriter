use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::OnceLock;

use super::input::is_key_down;
use super::window::post_message;
use super::{
    last_error, module_handle, Handle, HookProc, KeyHookDecider, Point, VK_CONTROL, VK_LSHIFT,
    VK_LWIN, VK_MENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, WM_KEYDOWN,
};

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;
const HC_ACTION: i32 = 0;
const WM_LBUTTONDOWN: usize = 0x0201;
const WM_LBUTTONUP: usize = 0x0202;

#[repr(C)]
struct KbdLlHookStruct {
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
struct MsLlHookStruct {
    pt: Point,
    mouse_data: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id_hook: i32, lpfn: HookProc, hmod: Handle, thread_id: u32) -> Handle;
    fn UnhookWindowsHookEx(hhk: Handle) -> i32;
    fn CallNextHookEx(hhk: Handle, n_code: i32, w_param: usize, l_param: isize) -> isize;
}

static HOOK_HOST: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static HOOK_MSG_ID: AtomicU32 = AtomicU32::new(0);
static HOOK_DECIDER: OnceLock<KeyHookDecider> = OnceLock::new();
static MOUSE_HOST: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static MOUSE_DOWN_MSG: AtomicU32 = AtomicU32::new(0);
static MOUSE_UP_MSG: AtomicU32 = AtomicU32::new(0);

extern "system" fn raw_ll_keyboard_proc(code: i32, w_param: usize, l_param: isize) -> isize {
    if code == HC_ACTION && w_param == WM_KEYDOWN as usize && l_param != 0 {
        let has_other_mod = is_key_down(i32::from(VK_CONTROL))
            || is_key_down(VK_MENU)
            || is_key_down(VK_LWIN)
            || is_key_down(VK_RWIN);
        if !has_other_mod {
            // SAFETY: Khi code == HC_ACTION trong WH_KEYBOARD_LL, l_param trỏ tới KbdLlHookStruct hợp lệ.
            let kb = unsafe { &*(l_param as *const KbdLlHookStruct) };
            if let Some(decide) = HOOK_DECIDER.get() {
                let shift = is_key_down(VK_SHIFT)
                    || is_key_down(i32::from(VK_LSHIFT))
                    || is_key_down(i32::from(VK_RSHIFT));
                if let Some((action, idx)) = decide(kb.vk_code, shift) {
                    let host = HOOK_HOST.load(Ordering::Acquire);
                    let msg_id = HOOK_MSG_ID.load(Ordering::Acquire);
                    if !host.is_null() && msg_id != 0 {
                        post_message(host, msg_id, action, idx);
                        return 1;
                    }
                }
            }
        }
    }
    // SAFETY: Chuyển tiếp mọi phím khác về chuỗi hook hệ thống.
    unsafe { CallNextHookEx(null_mut(), code, w_param, l_param) }
}

pub fn install_keyboard_hook(
    host: Handle,
    msg_id: u32,
    decide: KeyHookDecider,
) -> Result<Handle, u32> {
    let _ = HOOK_DECIDER.set(decide);
    HOOK_HOST.store(host, Ordering::Release);
    HOOK_MSG_ID.store(msg_id, Ordering::Release);
    // SAFETY: WH_KEYBOARD_LL cài hook mức thấp cho instance hiện tại với thread_id = 0.
    let hook =
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, raw_ll_keyboard_proc, module_handle(), 0) };
    if hook.is_null() {
        HOOK_HOST.store(null_mut(), Ordering::Release);
        Err(last_error())
    } else {
        Ok(hook)
    }
}

pub fn uninstall_keyboard_hook(hook: Handle) {
    HOOK_HOST.store(null_mut(), Ordering::Release);
    if !hook.is_null() {
        // SAFETY: hook là HHOOK hợp lệ đã được SetWindowsHookExW trả về.
        unsafe { UnhookWindowsHookEx(hook) };
    }
}

extern "system" fn raw_ll_mouse_proc(code: i32, w_param: usize, l_param: isize) -> isize {
    if code == HC_ACTION && l_param != 0 && (w_param == WM_LBUTTONDOWN || w_param == WM_LBUTTONUP) {
        let msg = if w_param == WM_LBUTTONDOWN {
            MOUSE_DOWN_MSG.load(Ordering::Acquire)
        } else {
            MOUSE_UP_MSG.load(Ordering::Acquire)
        };
        let host = MOUSE_HOST.load(Ordering::Acquire);
        if !host.is_null() && msg != 0 {
            // SAFETY: Khi code == HC_ACTION trong WH_MOUSE_LL, l_param trỏ tới MsLlHookStruct hợp lệ.
            let pt = unsafe { (*(l_param as *const MsLlHookStruct)).pt };
            post_message(host, msg, pt.x as isize as usize, pt.y as isize);
        }
    }
    // SAFETY: Chuyển tiếp mọi sự kiện chuột về chuỗi hook hệ thống.
    unsafe { CallNextHookEx(null_mut(), code, w_param, l_param) }
}

pub fn install_mouse_hook(host: Handle, down_msg: u32, up_msg: u32) -> Result<Handle, u32> {
    MOUSE_HOST.store(host, Ordering::Release);
    MOUSE_DOWN_MSG.store(down_msg, Ordering::Release);
    MOUSE_UP_MSG.store(up_msg, Ordering::Release);
    // SAFETY: WH_MOUSE_LL cài hook chuột mức thấp với thread_id = 0 trên instance hiện tại.
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, raw_ll_mouse_proc, module_handle(), 0) };
    if hook.is_null() {
        MOUSE_HOST.store(null_mut(), Ordering::Release);
        Err(last_error())
    } else {
        Ok(hook)
    }
}

pub fn uninstall_mouse_hook(hook: Handle) {
    MOUSE_HOST.store(null_mut(), Ordering::Release);
    if !hook.is_null() {
        // SAFETY: hook là HHOOK hợp lệ đã được SetWindowsHookExW trả về.
        unsafe { UnhookWindowsHookEx(hook) };
    }
}
