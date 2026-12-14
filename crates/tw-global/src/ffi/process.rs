//! Khởi chạy tiến trình ngoài qua `kernel32` (không dùng shell hay DLL phụ).

use std::ptr::null;

use super::{to_wide, Handle};

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: u32,
    dw_y: u32,
    dw_x_size: u32,
    dw_y_size: u32,
    dw_x_count_chars: u32,
    dw_y_count_chars: u32,
    dw_fill_attribute: u32,
    dw_flags: u32,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: Handle,
    h_std_output: Handle,
    h_std_error: Handle,
}

#[repr(C)]
struct ProcessInformation {
    h_process: Handle,
    h_thread: Handle,
    dw_process_id: u32,
    dw_thread_id: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateProcessW(
        application_name: *const u16,
        command_line: *mut u16,
        process_attributes: *const std::ffi::c_void,
        thread_attributes: *const std::ffi::c_void,
        inherit_handles: i32,
        creation_flags: u32,
        environment: *const std::ffi::c_void,
        current_directory: *const u16,
        startup_info: *const StartupInfoW,
        process_information: *mut ProcessInformation,
    ) -> i32;
    fn CloseHandle(object: Handle) -> i32;
}

/// Tạo dòng lệnh mở thư mục trong Windows Explorer, luôn bọc ngoặc kép quanh đường dẫn.
pub fn explorer_command(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"');
    format!("explorer.exe \"{trimmed}\"")
}

/// Mở thư mục bằng `explorer.exe` không chờ kết thúc; trả về `true` nếu tạo tiến trình thành công.
pub fn open_in_explorer(path: &str) -> bool {
    let mut cmd_w = to_wide(&explorer_command(path));
    // SAFETY: `StartupInfoW` khởi tạo bằng zeroed với `cb` khớp kích thước struct;
    // `cmd_w` là buffer UTF-16 mutable kết thúc NUL theo yêu cầu `CreateProcessW`.
    unsafe {
        let mut si: StartupInfoW = std::mem::zeroed();
        si.cb = std::mem::size_of::<StartupInfoW>() as u32;
        let mut pi: ProcessInformation = std::mem::zeroed();
        let ok = CreateProcessW(
            null(),
            cmd_w.as_mut_ptr(),
            null(),
            null(),
            0,
            0,
            null(),
            null(),
            &si,
            &mut pi,
        );
        if ok == 0 {
            return false;
        }
        if !pi.h_thread.is_null() {
            CloseHandle(pi.h_thread);
        }
        if !pi.h_process.is_null() {
            CloseHandle(pi.h_process);
        }
        true
    }
}
