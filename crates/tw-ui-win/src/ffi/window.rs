use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

use super::{last_error, to_wide, Hwnd, MsgHandler, Point, Rect, HANDLE, LPCWSTR};

type WndProc = extern "system" fn(HANDLE, u32, usize, isize) -> isize;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const CW_USEDEFAULT: i32 = -2_147_483_648;
const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const SW_SHOW: i32 = 5;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const HWND_TOPMOST: isize = -1;
const HWND_NOTOPMOST: isize = -2;
const LWA_ALPHA: u32 = 0x0000_0002;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const TME_LEAVE: u32 = 0x0000_0002;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const IDC_ARROW: usize = 32512;
const IDC_IBEAM: usize = 32513;
const IDI_APPLICATION: usize = 32512;
const MOD_NOREPEAT: u32 = 0x4000;
const WM_SETICON: u32 = 0x0080;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const IMAGE_ICON: u32 = 1;
const LR_LOADFROMFILE: u32 = 0x0010;

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    flags: u32,
}

#[repr(C)]
struct TrackMouseEventStruct {
    cb_size: u32,
    flags: u32,
    hwnd_track: HANDLE,
    hover_time: u32,
}

#[repr(C)]
struct WndClassW {
    style: u32,
    wnd_proc: WndProc,
    cls_extra: i32,
    wnd_extra: i32,
    instance: HANDLE,
    icon: HANDLE,
    cursor: HANDLE,
    background: HANDLE,
    menu_name: LPCWSTR,
    class_name: LPCWSTR,
}

#[repr(C)]
struct Msg {
    hwnd: HANDLE,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(wc: *const WndClassW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: LPCWSTR,
        window_name: LPCWSTR,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HANDLE,
        menu: HANDLE,
        instance: HANDLE,
        param: *mut c_void,
    ) -> HANDLE;
    fn DefWindowProcW(hwnd: HANDLE, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: HANDLE, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostQuitMessage(exit_code: i32);
    fn ShowWindow(hwnd: HANDLE, cmd_show: i32) -> i32;
    fn UpdateWindow(hwnd: HANDLE) -> i32;
    fn SetWindowTextW(hwnd: HANDLE, text: LPCWSTR) -> i32;
    fn GetClientRect(hwnd: HANDLE, rect: *mut Rect) -> i32;
    fn InvalidateRect(hwnd: HANDLE, rect: *const Rect, erase: i32) -> i32;
    fn SetFocus(hwnd: HANDLE) -> HANDLE;
    fn SetCapture(hwnd: HANDLE) -> HANDLE;
    fn ReleaseCapture() -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn SetProcessDpiAwarenessContext(value: HANDLE) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn GetDpiForWindow(hwnd: HANDLE) -> u32;
    fn SetTimer(hwnd: HANDLE, id: usize, elapse: u32, proc: *const c_void) -> usize;
    fn KillTimer(hwnd: HANDLE, id: usize) -> i32;
    fn LoadCursorW(instance: HANDLE, name: usize) -> HANDLE;
    fn LoadIconW(instance: HANDLE, name: usize) -> HANDLE;
    fn LoadImageW(
        inst: HANDLE,
        name: LPCWSTR,
        img_type: u32,
        cx: i32,
        cy: i32,
        fu_load: u32,
    ) -> HANDLE;
    fn DestroyIcon(icon: HANDLE) -> i32;
    fn SendMessageW(hwnd: HANDLE, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn DestroyWindow(hwnd: HANDLE) -> i32;
    fn SetWindowPos(
        hwnd: HANDLE,
        insert_after: HANDLE,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn SetLayeredWindowAttributes(hwnd: HANDLE, key: u32, alpha: u8, flags: u32) -> i32;
    fn ClientToScreen(hwnd: HANDLE, pt: *mut Point) -> i32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> HANDLE;
    fn MonitorFromWindow(hwnd: HANDLE, flags: u32) -> HANDLE;
    fn GetMonitorInfoW(monitor: HANDLE, info: *mut MonitorInfo) -> i32;
    fn PostMessageW(hwnd: HANDLE, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn TrackMouseEvent(tme: *mut TrackMouseEventStruct) -> i32;
    fn RegisterHotKey(hwnd: HANDLE, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: HANDLE, id: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: LPCWSTR) -> HANDLE;
}

thread_local! {
    static HANDLER: RefCell<Option<MsgHandler>> = RefCell::new(None);
    static BAR_HANDLER: RefCell<Option<MsgHandler>> = RefCell::new(None);
}

fn dispatch_handler(
    slot_cell: &RefCell<Option<MsgHandler>>,
    hwnd: HANDLE,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    let handled = {
        // Dùng try_borrow_mut để không panic nếu hộp thoại modal kích hoạt lại WM_PAINT.
        if let Ok(mut slot) = slot_cell.try_borrow_mut() {
            slot.as_mut()
                .and_then(|handler| handler(Hwnd(hwnd), msg, w_param, l_param))
        } else {
            None
        }
    };
    match handled {
        Some(res) => res,
        // SAFETY: Uỷ thác mọi thông điệp chưa xử lý (kể cả WM_IME_*) cho DefWindowProcW.
        None => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

extern "system" fn raw_wnd_proc(hwnd: HANDLE, msg: u32, w_param: usize, l_param: isize) -> isize {
    HANDLER.with(|cell| dispatch_handler(cell, hwnd, msg, w_param, l_param))
}

extern "system" fn raw_bar_wnd_proc(
    hwnd: HANDLE,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    BAR_HANDLER.with(|cell| dispatch_handler(cell, hwnd, msg, w_param, l_param))
}

pub fn install_handler(handler: MsgHandler) {
    HANDLER.with(|cell| *cell.borrow_mut() = Some(handler));
}

pub fn clear_handler() {
    HANDLER.with(|cell| *cell.borrow_mut() = None);
}

pub fn install_bar_handler(handler: MsgHandler) {
    BAR_HANDLER.with(|cell| *cell.borrow_mut() = Some(handler));
}

pub fn clear_bar_handler() {
    BAR_HANDLER.with(|cell| *cell.borrow_mut() = None);
}

pub fn enable_dpi_awareness() {
    let per_monitor_v2 = (-4isize) as HANDLE;
    // SAFETY: Truyền hằng DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 (-4) theo tài liệu Win32.
    let ok = unsafe { SetProcessDpiAwarenessContext(per_monitor_v2) };
    if ok == 0 {
        // SAFETY: Fallback trên bản Windows cũ hơn nếu PerMonitorV2 không được hỗ trợ.
        unsafe { SetProcessDPIAware() };
    }
}

fn register_class_with(class_name: &str, cursor_id: usize, wnd_proc: WndProc) -> Result<(), u32> {
    let name_w = to_wide(class_name);
    // SAFETY: GetModuleHandleW(null) và LoadCursorW không giữ con trỏ ngoài lệnh gọi.
    let (instance, cursor) =
        unsafe { (GetModuleHandleW(null()), LoadCursorW(null_mut(), cursor_id)) };
    let wc = WndClassW {
        style: CS_HREDRAW | CS_VREDRAW,
        wnd_proc,
        cls_extra: 0,
        wnd_extra: 0,
        instance,
        icon: null_mut(),
        cursor,
        background: null_mut(),
        menu_name: null(),
        class_name: name_w.as_ptr(),
    };
    // SAFETY: wc hợp lệ trong phạm vi lệnh gọi RegisterClassW.
    if unsafe { RegisterClassW(&wc) } == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn register_window_class(class_name: &str) -> Result<(), u32> {
    register_class_with(class_name, IDC_IBEAM, raw_wnd_proc)
}

pub fn register_bar_class(class_name: &str) -> Result<(), u32> {
    register_class_with(class_name, IDC_ARROW, raw_bar_wnd_proc)
}

#[allow(clippy::too_many_arguments)]
fn create_win_ex(
    ex_style: u32,
    class_name: &str,
    title: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    owner: HANDLE,
) -> Result<Hwnd, u32> {
    let class_w = to_wide(class_name);
    let title_w = to_wide(title);
    // SAFETY: Tạo cửa sổ Win32 trên instance hiện tại với tên lớp đã đăng ký.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(null());
        CreateWindowExW(
            ex_style,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            owner,
            null_mut(),
            instance,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        Err(last_error())
    } else {
        Ok(Hwnd(hwnd))
    }
}

pub fn create_window(class_name: &str, title: &str, width: i32, height: i32) -> Result<Hwnd, u32> {
    create_win_ex(
        0,
        class_name,
        title,
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        width,
        height,
        null_mut(),
    )
}

pub fn create_popup_window(class_name: &str, owner: Hwnd) -> Result<Hwnd, u32> {
    create_win_ex(
        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
        class_name,
        "",
        WS_POPUP,
        0,
        0,
        1,
        1,
        owner.0,
    )
}

pub fn destroy_window(hwnd: Hwnd) {
    // SAFETY: Huỷ cửa sổ popup hợp lệ trước khi đóng ứng dụng.
    unsafe { DestroyWindow(hwnd.0) };
}

pub fn set_layered_alpha(hwnd: Hwnd, alpha: u8) {
    // SAFETY: hwnd có cờ WS_EX_LAYERED nên SetLayeredWindowAttributes áp dụng alpha hợp lệ.
    unsafe { SetLayeredWindowAttributes(hwnd.0, 0, alpha, LWA_ALPHA) };
}

pub fn show_no_activate(hwnd: Hwnd) {
    // SAFETY: Hiển thị cửa sổ mà không cướp focus bàn phím của cửa sổ soạn thảo.
    unsafe { ShowWindow(hwnd.0, SW_SHOWNOACTIVATE) };
}

pub fn hide_window(hwnd: Hwnd) {
    // SAFETY: Ẩn cửa sổ popup hợp lệ.
    unsafe { ShowWindow(hwnd.0, SW_HIDE) };
}

pub fn set_window_pos(hwnd: Hwnd, x: i32, y: i32, w: i32, h: i32, show: bool) {
    let flags = SWP_NOACTIVATE | if show { SWP_SHOWWINDOW } else { 0 };
    // SAFETY: Đặt vị trí và kích thước cửa sổ topmost mà không kích hoạt.
    unsafe { SetWindowPos(hwnd.0, HWND_TOPMOST as HANDLE, x, y, w, h, flags) };
}

pub fn set_topmost(hwnd: Hwnd, on: bool) {
    let insert_after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: Đổi cờ topmost cho cửa sổ hợp lệ mà không thay đổi vị trí, kích thước hay focus.
    unsafe { SetWindowPos(hwnd.0, insert_after as HANDLE, 0, 0, 0, 0, flags) };
}

pub fn client_to_screen(hwnd: Hwnd, rc: Rect) -> Rect {
    let mut tl = Point {
        x: rc.left,
        y: rc.top,
    };
    let mut br = Point {
        x: rc.right,
        y: rc.bottom,
    };
    // SAFETY: Chuyển hai góc client sang toạ độ màn hình tuyệt đối.
    unsafe {
        ClientToScreen(hwnd.0, &mut tl);
        ClientToScreen(hwnd.0, &mut br);
    }
    Rect {
        left: tl.x,
        top: tl.y,
        right: br.x,
        bottom: br.y,
    }
}

pub fn monitor_work_area(hwnd: Hwnd, x: i32, y: i32) -> Rect {
    // SAFETY: Truy vấn vùng làm việc (trừ taskbar) của monitor gần toạ độ caret nhất.
    unsafe {
        let mut monitor = MonitorFromPoint(Point { x, y }, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            monitor = MonitorFromWindow(hwnd.0, MONITOR_DEFAULTTONEAREST);
        }
        let mut info: MonitorInfo = std::mem::zeroed();
        info.cb_size = std::mem::size_of::<MonitorInfo>() as u32;
        if !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != 0 {
            return info.rc_work;
        }
    }
    Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    }
}

pub fn post_message(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> bool {
    // SAFETY: Đưa thông điệp vào hàng đợi cửa sổ đích không đồng bộ.
    unsafe { PostMessageW(hwnd.0, msg, w_param, l_param) != 0 }
}

pub fn track_mouse_leave(hwnd: Hwnd) {
    let mut tme = TrackMouseEventStruct {
        cb_size: std::mem::size_of::<TrackMouseEventStruct>() as u32,
        flags: TME_LEAVE,
        hwnd_track: hwnd.0,
        hover_time: 0,
    };
    // SAFETY: Đăng ký nhận WM_MOUSELEAVE khi chuột rời vùng client của hwnd.
    unsafe { TrackMouseEvent(&mut tme) };
}

pub fn register_hotkey(hwnd: Hwnd, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
    // SAFETY: Đăng ký global hotkey gắn với hwnd trên thread hiện tại.
    if unsafe { RegisterHotKey(hwnd.0, id, mods | MOD_NOREPEAT, vk) } != 0 {
        Ok(())
    } else {
        Err(last_error())
    }
}

pub fn unregister_hotkey(hwnd: Hwnd, id: i32) {
    // SAFETY: Huỷ global hotkey id trên hwnd trước khi đóng cửa sổ.
    unsafe { UnregisterHotKey(hwnd.0, id) };
}

pub fn run_message_loop() {
    // SAFETY: Msg là struct POD Win32 hợp lệ khi khởi tạo 0; chạy vòng lặp thông điệp chuẩn.
    unsafe {
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn show_and_focus(hwnd: Hwnd) {
    // SAFETY: hwnd là cửa sổ hợp lệ vừa tạo.
    unsafe {
        ShowWindow(hwnd.0, SW_SHOW);
        UpdateWindow(hwnd.0);
        SetFocus(hwnd.0);
    }
}

pub fn set_window_text(hwnd: Hwnd, title: &str) {
    let title_w = to_wide(title);
    // SAFETY: title_w kết thúc NUL và sống hết lệnh gọi SetWindowTextW.
    unsafe { SetWindowTextW(hwnd.0, title_w.as_ptr()) };
}

pub fn client_rect(hwnd: Hwnd) -> Rect {
    let mut rc = Rect::default();
    // SAFETY: rc hợp lệ để GetClientRect ghi 4 trường i32.
    unsafe { GetClientRect(hwnd.0, &mut rc) };
    rc
}

pub fn invalidate_rect(hwnd: Hwnd, rect: Option<&Rect>) {
    let ptr = rect.map_or(null(), std::ptr::from_ref);
    // SAFETY: ptr là null hoặc trỏ tới Rect hợp lệ; erase=0 vì tự double buffer.
    unsafe { InvalidateRect(hwnd.0, ptr, 0) };
}

pub fn set_focus(hwnd: Hwnd) {
    // SAFETY: hwnd là cửa sổ hợp lệ.
    unsafe { SetFocus(hwnd.0) };
}

pub fn set_capture(hwnd: Hwnd) {
    // SAFETY: hwnd là cửa sổ hợp lệ.
    unsafe { SetCapture(hwnd.0) };
}

pub fn release_capture() {
    // SAFETY: Giải phóng mouse capture của thread hiện tại.
    unsafe { ReleaseCapture() };
}

pub fn is_key_down(vk: i32) -> bool {
    // SAFETY: Bit cao 0x8000 biểu thị phím đang được nhấn tại thời điểm xử lý message.
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn window_dpi(hwnd: Hwnd) -> u32 {
    // SAFETY: GetDpiForWindow trả DPI của monitor chứa hwnd (mặc định 96 nếu 0).
    let dpi = unsafe { GetDpiForWindow(hwnd.0) };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

pub fn set_timer(hwnd: Hwnd, id: usize, ms: u32) {
    // SAFETY: Đặt timer gửi WM_TIMER về hwnd, không dùng callback.
    unsafe { SetTimer(hwnd.0, id, ms, null()) };
}

pub fn kill_timer(hwnd: Hwnd, id: usize) {
    // SAFETY: Huỷ timer id trên hwnd.
    unsafe { KillTimer(hwnd.0, id) };
}

pub fn destroy_icon(icon: HANDLE) {
    if !icon.is_null() {
        // SAFETY: icon là HICON do LoadImageW tạo riêng khi nạp từ file.
        unsafe { DestroyIcon(icon) };
    }
}

fn load_exe_icon(size: i32) -> (HANDLE, bool) {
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

pub fn apply_window_icon(hwnd: Hwnd) -> (HANDLE, HANDLE) {
    let (small, own_small) = load_exe_icon(16);
    let (big, own_big) = load_exe_icon(32);
    // SAFETY: WM_SETICON gắn HICON nhỏ/lớn cho cửa sổ hợp lệ.
    unsafe {
        if !small.is_null() {
            SendMessageW(hwnd.0, WM_SETICON, ICON_SMALL, small as isize);
        }
        if !big.is_null() {
            SendMessageW(hwnd.0, WM_SETICON, ICON_BIG, big as isize);
        }
    }
    (
        if own_small { small } else { null_mut() },
        if own_big { big } else { null_mut() },
    )
}

pub fn post_quit(code: i32) {
    // SAFETY: Gửi WM_QUIT vào hàng đợi thread hiện tại.
    unsafe { PostQuitMessage(code) };
}
