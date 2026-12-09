use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null;

use super::{to_wide, wide_to_string_lossy, Hwnd, SaveChoice, HANDLE, LPCWSTR};

const MB_YESNOCANCEL: u32 = 0x0000_0003;
const MB_YESNO: u32 = 0x0000_0004;
const MB_OK: u32 = 0x0000_0000;
const MB_ICONQUESTION: u32 = 0x0000_0020;
const MB_ICONWARNING: u32 = 0x0000_0030;
const MB_ICONERROR: u32 = 0x0000_0010;
const IDYES: i32 = 6;
const IDNO: i32 = 7;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

#[repr(C)]
struct OpenFileNameW {
    struct_size: u32,
    hwnd_owner: HANDLE,
    instance: HANDLE,
    filter: LPCWSTR,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: LPCWSTR,
    title: LPCWSTR,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    def_ext: LPCWSTR,
    cust_data: isize,
    hook: *const c_void,
    template_name: LPCWSTR,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hwnd: HANDLE, text: LPCWSTR, caption: LPCWSTR, kind: u32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    fn GetSaveFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

fn file_filter_wide() -> Vec<u16> {
    "Text (*.txt)\0*.txt\0Markdown (*.md)\0*.md\0All (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect()
}

fn run_ofn_dialog(
    hwnd: Hwnd,
    title: &str,
    initial_name: Option<&str>,
    flags: u32,
    def_ext: Option<&str>,
    save: bool,
) -> Option<PathBuf> {
    let filter = file_filter_wide();
    let title_w = to_wide(title);
    let def_ext_w = def_ext.map(to_wide);
    let mut file_buf = vec![0u16; 1024];
    if let Some(name) = initial_name {
        for (dst, src) in file_buf.iter_mut().zip(name.encode_utf16()) {
            *dst = src;
        }
    }
    // SAFETY: OpenFileNameW là POD hợp lệ khi khởi tạo 0; các buffer sống hết lệnh gọi.
    let ok = unsafe {
        let mut ofn: OpenFileNameW = std::mem::zeroed();
        ofn.struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
        ofn.hwnd_owner = hwnd.0;
        ofn.filter = filter.as_ptr();
        ofn.filter_index = 1;
        ofn.file = file_buf.as_mut_ptr();
        ofn.max_file = file_buf.len() as u32;
        ofn.title = title_w.as_ptr();
        ofn.flags = flags;
        ofn.def_ext = def_ext_w.as_ref().map_or(null(), |w| w.as_ptr());
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    (ok != 0).then(|| PathBuf::from(wide_to_string_lossy(&file_buf)))
}

pub fn open_file_dialog(hwnd: Hwnd) -> Option<PathBuf> {
    run_ofn_dialog(
        hwnd,
        "Mở file",
        None,
        OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        None,
        false,
    )
}

pub fn save_file_dialog(hwnd: Hwnd, initial_name: Option<&str>) -> Option<PathBuf> {
    run_ofn_dialog(
        hwnd,
        "Lưu file",
        initial_name,
        OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        Some("txt"),
        true,
    )
}

fn msg_box(hwnd: Hwnd, title: &str, msg: &str, kind: u32) -> i32 {
    let msg_w = to_wide(msg);
    let title_w = to_wide(title);
    // SAFETY: msg_w và title_w kết thúc NUL trong phạm vi lệnh gọi MessageBoxW.
    unsafe { MessageBoxW(hwnd.0, msg_w.as_ptr(), title_w.as_ptr(), kind) }
}

pub fn ask_save_changes(hwnd: Hwnd, file_label: &str) -> SaveChoice {
    let msg = format!("Lưu thay đổi vào {file_label}?");
    match msg_box(
        hwnd,
        "TranslatorInput",
        &msg,
        MB_YESNOCANCEL | MB_ICONWARNING,
    ) {
        IDYES => SaveChoice::Yes,
        IDNO => SaveChoice::No,
        _ => SaveChoice::Cancel,
    }
}

pub fn ask_yes_no(hwnd: Hwnd, title: &str, msg: &str) -> bool {
    msg_box(hwnd, title, msg, MB_YESNO | MB_ICONQUESTION) == IDYES
}

pub fn show_error_box(hwnd: Hwnd, title: &str, msg: &str) {
    msg_box(hwnd, title, msg, MB_OK | MB_ICONERROR);
}

pub fn show_info_box(hwnd: Hwnd, title: &str, msg: &str) {
    msg_box(hwnd, title, msg, MB_OK | MB_ICONWARNING);
}
