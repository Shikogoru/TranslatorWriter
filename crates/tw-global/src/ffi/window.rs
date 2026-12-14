use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::thread::LocalKey;

use tw_ui_win::Rect;

use super::{
    current_process_id, last_error, module_handle, to_wide, Handle, HostMsgHandler, Lpcwstr, Point,
    WndProc, BM_GETCHECK, BM_SETCHECK, BST_CHECKED, BST_UNCHECKED, CB_ADDSTRING, CB_GETCURSEL,
    CB_SETCURSEL, COLOR_BTNFACE_PLUS_1, DEFAULT_GUI_FONT, ERROR_CLASS_ALREADY_EXISTS,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_HIDE, SW_SHOW, WM_SETFONT,
};

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: Lpcwstr,
    class_name: Lpcwstr,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> Handle;
    fn GetClassNameW(hwnd: Handle, class_name: *mut u16, max_count: i32) -> i32;
    fn FindWindowExW(parent: Handle, after: Handle, class: Lpcwstr, title: Lpcwstr) -> Handle;
    fn GetWindowThreadProcessId(hwnd: Handle, process_id: *mut u32) -> u32;
    fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
    fn RegisterClassW(wc: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex: u32,
        cls: Lpcwstr,
        txt: Lpcwstr,
        st: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        p: Handle,
        m: Handle,
        i: Handle,
        l: Handle,
    ) -> Handle;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn DefWindowProcW(hwnd: Handle, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(exit_code: i32);
    fn SetTimer(hwnd: Handle, id: usize, elapse: u32, proc: *const c_void) -> usize;
    fn KillTimer(hwnd: Handle, id: usize) -> i32;
    fn PostMessageW(hwnd: Handle, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SendMessageW(hwnd: Handle, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn SetWindowTextW(hwnd: Handle, text: Lpcwstr) -> i32;
    fn ShowWindow(hwnd: Handle, cmd_show: i32) -> i32;
    fn SetFocus(hwnd: Handle) -> Handle;
    fn IsWindow(hwnd: Handle) -> i32;
    fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> i32;
    fn IsDialogMessageW(dlg: Handle, msg: *const Msg) -> i32;
    fn LoadCursorW(instance: Handle, cursor_name: usize) -> Handle;
    fn LoadIconW(instance: Handle, name: usize) -> Handle;
    fn SetForegroundWindow(hwnd: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(i: i32) -> Handle;
}

thread_local! {
    static HOST_HANDLER: RefCell<Option<HostMsgHandler>> = RefCell::new(None);
    static SETTINGS_HANDLER: RefCell<Option<HostMsgHandler>> = RefCell::new(None);
    static ABOUT_HANDLER: RefCell<Option<HostMsgHandler>> = RefCell::new(None);
    static SETTINGS_HWND: Cell<Handle> = const { Cell::new(null_mut()) };
    static ABOUT_HWND: Cell<Handle> = const { Cell::new(null_mut()) };
}

fn dispatch_wnd_proc(
    slot: &'static LocalKey<RefCell<Option<HostMsgHandler>>>,
    hwnd: Handle,
    msg: u32,
    w: usize,
    l: isize,
) -> isize {
    // Nhân bản Rc rồi thả borrow trước khi gọi để DestroyWindow -> WM_DESTROY chạy lồng được.
    let handler = slot.with(|cell| cell.try_borrow().ok().and_then(|s| s.clone()));
    match handler.and_then(|h| h(hwnd, msg, w, l)) {
        Some(res) => res,
        // SAFETY: Uỷ thác mọi thông điệp chưa xử lý cho DefWindowProcW.
        None => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

extern "system" fn raw_host_wnd_proc(h: Handle, m: u32, w: usize, l: isize) -> isize {
    dispatch_wnd_proc(&HOST_HANDLER, h, m, w, l)
}

extern "system" fn raw_settings_wnd_proc(h: Handle, m: u32, w: usize, l: isize) -> isize {
    dispatch_wnd_proc(&SETTINGS_HANDLER, h, m, w, l)
}

extern "system" fn raw_about_wnd_proc(h: Handle, m: u32, w: usize, l: isize) -> isize {
    dispatch_wnd_proc(&ABOUT_HANDLER, h, m, w, l)
}

pub fn set_host_handler(handler: Option<HostMsgHandler>) {
    HOST_HANDLER.with(|cell| *cell.borrow_mut() = handler);
}

pub fn set_settings_handler(handler: Option<HostMsgHandler>) {
    SETTINGS_HANDLER.with(|cell| *cell.borrow_mut() = handler);
}

pub fn set_about_handler(handler: Option<HostMsgHandler>) {
    ABOUT_HANDLER.with(|cell| *cell.borrow_mut() = handler);
}

pub fn set_active_settings_hwnd(hwnd: Handle) {
    SETTINGS_HWND.with(|cell| cell.set(hwnd));
}

pub fn active_settings_hwnd() -> Handle {
    SETTINGS_HWND.with(Cell::get)
}

pub fn set_active_about_hwnd(hwnd: Handle) {
    ABOUT_HWND.with(|cell| cell.set(hwnd));
}

pub fn active_about_hwnd() -> Handle {
    ABOUT_HWND.with(Cell::get)
}

pub fn register_window_class(name: &str, is_settings: bool) -> Result<(), u32> {
    let wnd_proc = if is_settings {
        raw_settings_wnd_proc
    } else {
        raw_host_wnd_proc
    };
    register_class_with_proc(name, wnd_proc, is_settings)
}

pub fn register_about_class(name: &str) -> Result<(), u32> {
    register_class_with_proc(name, raw_about_wnd_proc, true)
}

fn register_class_with_proc(
    name: &str,
    wnd_proc: extern "system" fn(Handle, u32, usize, isize) -> isize,
    with_dialog_defaults: bool,
) -> Result<(), u32> {
    let class_w = to_wide(name);
    // SAFETY: Đăng ký WndClassW với wnd_proc hợp lệ trên module hiện tại.
    let atom = unsafe {
        let opt = |v: Handle| if with_dialog_defaults { v } else { null_mut() };
        let wc = WndClassW {
            style: 0,
            wnd_proc,
            cls_extra: 0,
            wnd_extra: 0,
            instance: module_handle(),
            icon: opt(LoadIconW(null_mut(), IDI_APPLICATION)),
            cursor: opt(LoadCursorW(null_mut(), IDC_ARROW)),
            background: opt(COLOR_BTNFACE_PLUS_1 as Handle),
            menu_name: null(),
            class_name: class_w.as_ptr(),
        };
        RegisterClassW(&wc)
    };
    if atom != 0 {
        return Ok(());
    }
    let err = last_error();
    if with_dialog_defaults && err == ERROR_CLASS_ALREADY_EXISTS {
        Ok(())
    } else {
        Err(err)
    }
}

pub fn create_win_ex(
    ex: u32,
    class: &str,
    text: &str,
    style: u32,
    r: (i32, i32, i32, i32),
    parent: Handle,
    menu_or_id: usize,
) -> Result<Handle, u32> {
    let class_w = to_wide(class);
    let text_w = to_wide(text);
    // SAFETY: Gọi CreateWindowExW với chuỗi UTF-16 NUL-terminated và handle hợp lệ.
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            class_w.as_ptr(),
            text_w.as_ptr(),
            style,
            r.0,
            r.1,
            r.2,
            r.3,
            parent,
            menu_or_id as Handle,
            module_handle(),
            null_mut(),
        )
    };
    if hwnd.is_null() {
        Err(last_error())
    } else {
        Ok(hwnd)
    }
}

pub fn destroy_window(hwnd: Handle) {
    // SAFETY: Huỷ cửa sổ hợp lệ khi thoát.
    unsafe { DestroyWindow(hwnd) };
}

pub fn run_message_loop() {
    // SAFETY: Vòng lặp Win32 chuẩn; ưu tiên IsDialogMessageW cho hộp thoại đang mở.
    unsafe {
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let dlg = SETTINGS_HWND.with(Cell::get);
            if !dlg.is_null() && IsWindow(dlg) != 0 && IsDialogMessageW(dlg, &msg) != 0 {
                continue;
            }
            let about = ABOUT_HWND.with(Cell::get);
            if !about.is_null() && IsWindow(about) != 0 && IsDialogMessageW(about, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn post_quit(exit_code: i32) {
    // SAFETY: Gửi WM_QUIT cho message loop hiện tại.
    unsafe { PostQuitMessage(exit_code) };
}

pub(super) fn post_message(hwnd: Handle, msg: u32, w_param: usize, l_param: isize) -> bool {
    // SAFETY: Đẩy thông điệp vào hàng đợi cửa sổ đích hợp lệ.
    unsafe { PostMessageW(hwnd, msg, w_param, l_param) != 0 }
}

pub fn set_timer(hwnd: Handle, id: usize, elapse_ms: u32) {
    // SAFETY: Đăng ký timer trên hwnd gửi WM_TIMER.
    unsafe { SetTimer(hwnd, id, elapse_ms, null()) };
}

pub fn kill_timer(hwnd: Handle, id: usize) {
    // SAFETY: Huỷ timer id trên hwnd nếu đang hoạt động.
    unsafe { KillTimer(hwnd, id) };
}

pub(super) fn send_msg(hwnd: Handle, msg: u32, w_param: usize, l_param: isize) -> isize {
    // SAFETY: Gửi thông điệp đồng bộ tới hwnd/control Win32 hợp lệ.
    unsafe { SendMessageW(hwnd, msg, w_param, l_param) }
}

pub fn default_gui_font() -> Handle {
    // SAFETY: Font stock hệ thống dùng chung không cần xoá.
    unsafe { GetStockObject(DEFAULT_GUI_FONT) }
}

pub fn set_control_font(hwnd: Handle, font: Handle) {
    if !hwnd.is_null() && !font.is_null() {
        send_msg(hwnd, WM_SETFONT, font as usize, 1);
    }
}

pub fn combo_add_string(hwnd: Handle, text: &str) {
    let text_w = to_wide(text);
    send_msg(hwnd, CB_ADDSTRING, 0, text_w.as_ptr() as isize);
}

pub fn combo_set_cur_sel(hwnd: Handle, idx: usize) {
    send_msg(hwnd, CB_SETCURSEL, idx, 0);
}

pub fn combo_get_cur_sel(hwnd: Handle) -> Option<usize> {
    usize::try_from(send_msg(hwnd, CB_GETCURSEL, 0, 0)).ok()
}

pub fn button_set_check(hwnd: Handle, checked: bool) {
    send_msg(
        hwnd,
        BM_SETCHECK,
        if checked { BST_CHECKED } else { BST_UNCHECKED },
        0,
    );
}

pub fn button_get_check(hwnd: Handle) -> bool {
    send_msg(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}

pub fn set_window_text(hwnd: Handle, text: &str) {
    let text_w = to_wide(text);
    // SAFETY: SetWindowTextW nhận con trỏ UTF-16 NUL-terminated hợp lệ.
    unsafe { SetWindowTextW(hwnd, text_w.as_ptr()) };
}

pub fn set_topmost(hwnd: Handle, on: bool) {
    let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: Đổi cờ topmost mà không đổi vị trí/kích thước cửa sổ.
    unsafe {
        SetWindowPos(
            hwnd,
            after as Handle,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

pub fn show_window(hwnd: Handle, show: bool) {
    // SAFETY: ShowWindow hiển thị hoặc ẩn cửa sổ hợp lệ.
    unsafe { ShowWindow(hwnd, if show { SW_SHOW } else { SW_HIDE }) };
}

pub fn set_focus(hwnd: Handle) {
    // SAFETY: SetFocus đặt focus tới hwnd hợp lệ trên thread hiện tại.
    unsafe { SetFocus(hwnd) };
}

pub fn set_foreground_window(hwnd: Handle) {
    // SAFETY: SetForegroundWindow đưa cửa sổ lên trước.
    unsafe { SetForegroundWindow(hwnd) };
}

pub fn is_window(hwnd: Handle) -> bool {
    // SAFETY: IsWindow kiểm tra handle cửa sổ còn hợp lệ.
    !hwnd.is_null() && unsafe { IsWindow(hwnd) != 0 }
}

pub fn get_foreground_window() -> Handle {
    // SAFETY: GetForegroundWindow trả HWND đang giữ focus.
    unsafe { GetForegroundWindow() }
}

pub fn get_class_name(hwnd: Handle) -> String {
    if hwnd.is_null() {
        return "<none>".to_string();
    }
    let mut buf = [0u16; 128];
    // SAFETY: buf là mảng stack 128 u16 hợp lệ.
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return "<none>".to_string();
    }
    String::from_utf16_lossy(buf.get(..(len as usize).min(buf.len())).unwrap_or(&[]))
}

pub fn find_own_window_rect(class_name: &str) -> Option<Rect> {
    let class_w = to_wide(class_name);
    let self_pid = current_process_id();
    // SAFETY: FindWindowExW, GetWindowThreadProcessId và GetWindowRect đọc cửa sổ cùng PID.
    unsafe {
        let mut cur = FindWindowExW(null_mut(), null_mut(), class_w.as_ptr(), null());
        while !cur.is_null() {
            let mut pid = 0u32;
            GetWindowThreadProcessId(cur, &mut pid);
            if pid == self_pid {
                let mut rc = Rect::default();
                if GetWindowRect(cur, &mut rc) != 0 {
                    return Some(rc);
                }
            }
            cur = FindWindowExW(null_mut(), cur, class_w.as_ptr(), null());
        }
    }
    None
}
