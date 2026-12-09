use super::gdi::{DeleteObject, SelectObject};
use super::{
    last_error, to_wide, wide_to_string_lossy, FontHandle, ScreenDc, Size, HANDLE, LPCWSTR,
};

const GGI_MARK_NONEXISTING_GLYPHS: u32 = 0x0001;

#[repr(C)]
#[derive(Default)]
struct TextMetricW {
    height: i32,
    ascent: i32,
    descent: i32,
    internal_leading: i32,
    external_leading: i32,
    ave_char_width: i32,
    max_char_width: i32,
    weight: i32,
    overhang: i32,
    digitized_aspect_x: i32,
    digitized_aspect_y: i32,
    first_char: u16,
    last_char: u16,
    default_char: u16,
    break_char: u16,
    italic: u8,
    underlined: u8,
    struck_out: u8,
    pitch_and_family: u8,
    char_set: u8,
}

#[link(name = "gdi32")]
extern "system" {
    fn GetTextExtentPoint32W(hdc: HANDLE, text: LPCWSTR, len: i32, size: *mut Size) -> i32;
    fn GetTextMetricsW(hdc: HANDLE, tm: *mut TextMetricW) -> i32;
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
        face_name: LPCWSTR,
    ) -> HANDLE;
    fn GetTextFaceW(hdc: HANDLE, count: i32, name: *mut u16) -> i32;
    fn GetGlyphIndicesW(
        hdc: HANDLE,
        text: LPCWSTR,
        count: i32,
        indices: *mut u16,
        flags: u32,
    ) -> u32;
}

impl Drop for FontHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 là HFONT tạo bởi CreateFontW và chưa bị giải phóng.
            unsafe { DeleteObject(self.0) };
        }
    }
}

pub fn create_font(face: &str, height: i32) -> Result<FontHandle, u32> {
    let face_w = to_wide(face);
    // SAFETY: face_w kết thúc NUL; HFONT được giải phóng bởi FontHandle::drop.
    let hfont = unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            0,
            0,
            face_w.as_ptr(),
        )
    };
    if hfont.is_null() {
        Err(last_error())
    } else {
        Ok(FontHandle(hfont))
    }
}

pub fn font_face_matches(dc: &ScreenDc, font: &FontHandle, expected: &str) -> bool {
    let mut buf = [0u16; 64];
    // SAFETY: Chọn font vào dc và đọc tên face thực tế qua GetTextFaceW để phát hiện GDI thay thế font.
    let len = unsafe {
        let old = SelectObject(dc.0, font.0);
        let copied = GetTextFaceW(dc.0, buf.len() as i32, buf.as_mut_ptr());
        SelectObject(dc.0, old);
        copied
    };
    if len <= 0 {
        return false;
    }
    let actual = wide_to_string_lossy(buf.get(..len as usize).unwrap_or(&[]));
    actual.eq_ignore_ascii_case(expected)
}

pub fn has_glyph(dc: &ScreenDc, font: &FontHandle, ch: char) -> bool {
    let mut utf16 = [0u16; 2];
    let slice = ch.encode_utf16(&mut utf16);
    if slice.len() != 1 {
        return false;
    }
    let mut glyph: u16 = 0;
    // SAFETY: Chọn font tạm vào dc, đọc 1 glyph index, rồi phục hồi font gốc.
    let ok = unsafe {
        let old = SelectObject(dc.0, font.0);
        let count = GetGlyphIndicesW(
            dc.0,
            slice.as_ptr(),
            1,
            &mut glyph,
            GGI_MARK_NONEXISTING_GLYPHS,
        );
        SelectObject(dc.0, old);
        count != u32::MAX && count > 0
    };
    ok && glyph != 0xFFFF
}

pub fn text_metrics(dc: &ScreenDc, font: &FontHandle) -> Result<(i32, i32), u32> {
    let mut tm = TextMetricW::default();
    // SAFETY: Chọn font vào dc, đọc TextMetricW, phục hồi font gốc.
    let ok = unsafe {
        let old = SelectObject(dc.0, font.0);
        let res = GetTextMetricsW(dc.0, &mut tm);
        SelectObject(dc.0, old);
        res
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok((tm.ascent, tm.descent))
    }
}

pub fn text_width(dc: &ScreenDc, font: &FontHandle, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let len = i32::try_from(units.len()).unwrap_or(i32::MAX);
    let mut size = Size::default();
    // SAFETY: units có độ dài len UTF-16 code unit; GetTextExtentPoint32W đo chính xác bề rộng.
    unsafe {
        let old = SelectObject(dc.0, font.0);
        GetTextExtentPoint32W(dc.0, units.as_ptr(), len, &mut size);
        SelectObject(dc.0, old);
    }
    size.cx
}
