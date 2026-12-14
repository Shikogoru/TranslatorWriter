use super::{to_wide, Handle, Lpcwstr};

const FW_NORMAL: i32 = 400;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_PITCH: u32 = 0;

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face_name: Lpcwstr,
    ) -> Handle;
    fn DeleteObject(obj: Handle) -> i32;
}

pub fn create_ui_font(dpi: u32, pt: i32, bold: bool) -> Handle {
    let height = -((pt * dpi as i32 + 36) / 72);
    let weight = if bold { FW_BOLD } else { FW_NORMAL };
    let face = to_wide("Segoe UI");
    // SAFETY: face kết thúc bằng NUL; CreateFontW trả HFONT hoặc null.
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            face.as_ptr(),
        )
    }
}

pub fn delete_gdi_object(obj: Handle) {
    if !obj.is_null() {
        // SAFETY: obj là GDI HFONT hợp lệ do CreateFontW tạo và chưa được giải phóng.
        unsafe {
            DeleteObject(obj);
        }
    }
}
