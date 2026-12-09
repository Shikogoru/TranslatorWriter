use std::ptr::null_mut;

use super::{
    last_error, FontHandle, Hwnd, MemoryDc, PaintDc, PaintStruct, Rect, ScreenDc, HANDLE, LPCWSTR,
};

const TRANSPARENT: i32 = 1;
const SRCCOPY: u32 = 0x00CC_0020;
const NULL_PEN: i32 = 8;

#[link(name = "user32")]
extern "system" {
    fn BeginPaint(hwnd: HANDLE, ps: *mut PaintStruct) -> HANDLE;
    fn EndPaint(hwnd: HANDLE, ps: *const PaintStruct) -> i32;
    fn FillRect(hdc: HANDLE, rect: *const Rect, brush: HANDLE) -> i32;
    fn GetDC(hwnd: HANDLE) -> HANDLE;
    fn ReleaseDC(hwnd: HANDLE, hdc: HANDLE) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HANDLE) -> HANDLE;
    fn CreateCompatibleBitmap(hdc: HANDLE, cx: i32, cy: i32) -> HANDLE;
    fn BitBlt(
        dest: HANDLE,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        src: HANDLE,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    pub(super) fn SelectObject(hdc: HANDLE, obj: HANDLE) -> HANDLE;
    pub(super) fn DeleteObject(obj: HANDLE) -> i32;
    fn DeleteDC(hdc: HANDLE) -> i32;
    fn SetBkMode(hdc: HANDLE, mode: i32) -> i32;
    fn SetTextColor(hdc: HANDLE, color: u32) -> u32;
    fn TextOutW(hdc: HANDLE, x: i32, y: i32, text: LPCWSTR, len: i32) -> i32;
    fn Rectangle(hdc: HANDLE, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn CreateSolidBrush(color: u32) -> HANDLE;
    fn GetStockObject(index: i32) -> HANDLE;
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 là HDC lấy từ GetDC(null).
            unsafe { ReleaseDC(null_mut(), self.0) };
        }
    }
}

impl Drop for PaintDc {
    fn drop(&mut self) {
        // SAFETY: self.hwnd và self.ps khớp cặp BeginPaint/EndPaint.
        unsafe { EndPaint(self.hwnd.0, &self.ps) };
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: Phục hồi bitmap gốc trước khi xoá HBITMAP và memory HDC.
        unsafe {
            if !self.old_bmp.is_null() {
                SelectObject(self.hdc, self.old_bmp);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
            }
        }
    }
}

pub fn screen_dc() -> Result<ScreenDc, u32> {
    // SAFETY: GetDC(null) trả DC màn hình dùng để đo font và giải phóng trong Drop.
    let dc = unsafe { GetDC(null_mut()) };
    if dc.is_null() {
        Err(last_error())
    } else {
        Ok(ScreenDc(dc))
    }
}

pub fn begin_paint(hwnd: Hwnd) -> Result<PaintDc, u32> {
    // SAFETY: PaintStruct là POD Win32 hợp lệ khi khởi tạo 0; EndPaint được gọi trong Drop.
    unsafe {
        let mut ps: PaintStruct = std::mem::zeroed();
        let hdc = BeginPaint(hwnd.0, &mut ps);
        if hdc.is_null() {
            Err(last_error())
        } else {
            Ok(PaintDc { hwnd, ps, hdc })
        }
    }
}

pub fn create_memory_dc(paint: &PaintDc, width: i32, height: i32) -> Result<MemoryDc, u32> {
    let w = width.max(1);
    let h = height.max(1);
    // SAFETY: Tạo compatible DC + bitmap để double buffer, tự giải phóng trong Drop.
    unsafe {
        let hdc = CreateCompatibleDC(paint.hdc);
        if hdc.is_null() {
            return Err(last_error());
        }
        let bmp = CreateCompatibleBitmap(paint.hdc, w, h);
        if bmp.is_null() {
            let err = last_error();
            DeleteDC(hdc);
            return Err(err);
        }
        let old_bmp = SelectObject(hdc, bmp);
        Ok(MemoryDc {
            hdc,
            bmp,
            old_bmp,
            width: w,
            height: h,
        })
    }
}

impl MemoryDc {
    pub fn blit_to(&self, paint: &PaintDc) {
        // SAFETY: Chép toàn bộ buffer bộ nhớ sang PaintDc bằng BitBlt SRCCOPY.
        unsafe {
            BitBlt(
                paint.hdc,
                0,
                0,
                self.width,
                self.height,
                self.hdc,
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

pub fn fill_rect(mem: &MemoryDc, rect: Rect, color: u32) {
    // SAFETY: Brush tạo bởi CreateSolidBrush được xoá ngay sau FillRect.
    unsafe {
        let brush = CreateSolidBrush(color);
        if !brush.is_null() {
            FillRect(mem.hdc, &rect, brush);
            DeleteObject(brush);
        }
    }
}

pub fn draw_solid_rect(mem: &MemoryDc, rect: Rect, color: u32) {
    // SAFETY: Dùng NULL_PEN + CreateSolidBrush rồi phục hồi pen/brush cũ trước khi DeleteObject.
    unsafe {
        let brush = CreateSolidBrush(color);
        if brush.is_null() {
            return;
        }
        let null_pen = GetStockObject(NULL_PEN);
        let old_pen = SelectObject(mem.hdc, null_pen);
        let old_brush = SelectObject(mem.hdc, brush);
        Rectangle(
            mem.hdc,
            rect.left,
            rect.top,
            rect.right + 1,
            rect.bottom + 1,
        );
        SelectObject(mem.hdc, old_brush);
        SelectObject(mem.hdc, old_pen);
        DeleteObject(brush);
    }
}

pub fn draw_text(mem: &MemoryDc, font: &FontHandle, x: i32, y: i32, text: &str, color: u32) {
    if text.is_empty() {
        return;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let len = i32::try_from(units.len()).unwrap_or(i32::MAX);
    // SAFETY: Chọn font, đặt chế độ trong suốt + màu chữ, gọi TextOutW, rồi phục hồi font cũ.
    unsafe {
        let old = SelectObject(mem.hdc, font.0);
        SetBkMode(mem.hdc, TRANSPARENT);
        SetTextColor(mem.hdc, color);
        TextOutW(mem.hdc, x, y, units.as_ptr(), len);
        SelectObject(mem.hdc, old);
    }
}
