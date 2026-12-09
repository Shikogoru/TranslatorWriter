use std::sync::OnceLock;

use tw_ui_win::Rect;

use super::{to_wide, Handle, Lpcwstr, Point};

const MONITOR_DEFAULTTONULL: u32 = 0;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
const MDT_EFFECTIVE_DPI: u32 = 0;

type GetDpiForMonitorFn = extern "system" fn(Handle, u32, *mut u32, *mut u32) -> i32;

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(pt: *mut Point) -> i32;
    fn MonitorFromPoint(pt: Point, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn GetDpiForSystem() -> u32;
    fn SetProcessDpiAwarenessContext(value: Handle) -> i32;
    fn SetProcessDPIAware() -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: Lpcwstr) -> Handle;
    fn GetProcAddress(module: Handle, name: *const std::ffi::c_char) -> Handle;
}

pub fn enable_dpi_awareness() {
    // SAFETY: Gọi trước khi tạo cửa sổ để dùng Per-Monitor v2 DPI, fallback SetProcessDPIAware.
    unsafe {
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 as Handle) == 0
        {
            SetProcessDPIAware();
        }
    }
}

pub fn get_cursor_pos() -> (i32, i32) {
    let mut pt = Point::default();
    // SAFETY: pt là vùng nhớ Point hợp lệ trên stack.
    unsafe { GetCursorPos(&mut pt) };
    (pt.x, pt.y)
}

fn work_area_with_flags(x: i32, y: i32, flags: u32) -> Option<Rect> {
    let pt = Point { x, y };
    let mut info = MonitorInfo {
        cb_size: std::mem::size_of::<MonitorInfo>() as u32,
        rc_monitor: Rect::default(),
        rc_work: Rect::default(),
        flags: 0,
    };
    // SAFETY: MonitorFromPoint trả HMONITOR hợp lệ hoặc null; info có cb_size đúng chuẩn.
    let ok = unsafe {
        let mon = MonitorFromPoint(pt, flags);
        !mon.is_null() && GetMonitorInfoW(mon, &mut info) != 0
    };
    ok.then_some(info.rc_work)
}

pub fn monitor_work_area_exact(x: i32, y: i32) -> Option<Rect> {
    work_area_with_flags(x, y, MONITOR_DEFAULTTONULL)
}

pub fn monitor_work_area(x: i32, y: i32) -> Rect {
    work_area_with_flags(x, y, MONITOR_DEFAULTTONEAREST).unwrap_or(Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    })
}

pub fn get_dpi_for_system() -> u32 {
    // SAFETY: GetDpiForSystem không nhận con trỏ và trả DPI hệ thống (0 nếu lỗi).
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

fn load_get_dpi_for_monitor() -> Option<GetDpiForMonitorFn> {
    static PTR: OnceLock<usize> = OnceLock::new();
    let addr = *PTR.get_or_init(|| {
        let dll = to_wide("Shcore.dll");
        // SAFETY: Tải động Shcore.dll theo tên cố định; trả 0 nếu hệ thống không có.
        let module = unsafe { LoadLibraryW(dll.as_ptr()) };
        if module.is_null() {
            return 0;
        }
        // SAFETY: GetProcAddress tra cứu hàm GetDpiForMonitor từ HMODULE hợp lệ; chuỗi kết thúc bằng NUL.
        unsafe { GetProcAddress(module, c"GetDpiForMonitor".as_ptr()) as usize }
    });
    if addr == 0 {
        None
    } else {
        // SAFETY: Địa chỉ khác 0 do GetProcAddress("GetDpiForMonitor") trả về khớp chữ ký extern "system" chuẩn Windows.
        Some(unsafe { std::mem::transmute::<usize, GetDpiForMonitorFn>(addr) })
    }
}

pub fn get_dpi_for_point(x: i32, y: i32) -> u32 {
    if let Some(get_dpi_for_monitor) = load_get_dpi_for_monitor() {
        // SAFETY: MonitorFromPoint trả HMONITOR hợp lệ hoặc null khi tìm monitor gần nhất.
        let mon = unsafe { MonitorFromPoint(Point { x, y }, MONITOR_DEFAULTTONEAREST) };
        if !mon.is_null() {
            let mut dpi_x = 0u32;
            let mut dpi_y = 0u32;
            let hr = get_dpi_for_monitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
            if hr == 0 && dpi_x > 0 {
                return dpi_x;
            }
        }
    }
    get_dpi_for_system()
}
