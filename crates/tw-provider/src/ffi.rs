use std::ffi::c_void;
use std::ptr::{null, null_mut};

pub const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
pub const WINHTTP_ACCESS_TYPE_NAMED_PROXY: u32 = 3;
pub const WINHTTP_OPTION_PROXY: u32 = 38;
pub const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
pub const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
pub const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
pub const WINHTTP_QUERY_RAW_HEADERS_CRLF: u32 = 22;
pub const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
pub const WINHTTP_ADDREQ_FLAG_REPLACE: u32 = 0x8000_0000;

pub const ERROR_WINHTTP_TIMEOUT: u32 = 12002;
pub const ERROR_WINHTTP_NAME_NOT_RESOLVED: u32 = 12007;
pub const ERROR_WINHTTP_CANNOT_CONNECT: u32 = 12029;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

#[repr(C)]
struct WinHttpProxyInfo {
    access_type: u32,
    proxy: *const u16,
    proxy_bypass: *const u16,
}

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        user_agent: *const u16,
        access_type: u32,
        proxy_name: *const u16,
        proxy_bypass: *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpConnect(
        session: *mut c_void,
        server_name: *const u16,
        server_port: u16,
        reserved: u32,
    ) -> *mut c_void;
    fn WinHttpOpenRequest(
        connect: *mut c_void,
        verb: *const u16,
        object_name: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSetTimeouts(
        handle: *mut c_void,
        resolve_timeout: i32,
        connect_timeout: i32,
        send_timeout: i32,
        receive_timeout: i32,
    ) -> i32;
    fn WinHttpSetOption(
        handle: *mut c_void,
        option: u32,
        buffer: *const c_void,
        buffer_length: u32,
    ) -> i32;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_length: u32,
        optional: *mut c_void,
        optional_length: u32,
        total_length: u32,
        context: usize,
    ) -> i32;
    fn WinHttpAddRequestHeaders(
        request: *mut c_void,
        headers: *const u16,
        headers_length: u32,
        modifiers: u32,
    ) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_length: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        request: *mut c_void,
        buffer: *mut c_void,
        number_of_bytes_to_read: u32,
        number_of_bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

pub struct Handle(*mut c_void);

// SAFETY: Handle WinHTTP chỉ được chuyển sở hữu sang một worker thread duy nhất, không chia sẻ đồng thời.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 là handle WinHTTP hợp lệ được tạo bởi WinHttp* và chưa đóng trước đó.
            unsafe {
                WinHttpCloseHandle(self.0);
            }
            self.0 = null_mut();
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error() -> u32 {
    // SAFETY: GetLastError đọc mã lỗi thread-local từ kernel32, không tham số con trỏ.
    unsafe { GetLastError() }
}

pub fn open_session(user_agent: &str) -> Result<Handle, u32> {
    let ua = to_wide(user_agent);
    // SAFETY: ua kết thúc bằng NUL; các con trỏ tuỳ chọn là null theo tài liệu WinHttpOpen.
    let raw = unsafe {
        WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        )
    };
    if raw.is_null() {
        Err(last_error())
    } else {
        Ok(Handle(raw))
    }
}

pub fn set_timeouts(
    handle: &Handle,
    resolve_ms: i32,
    connect_ms: i32,
    send_ms: i32,
    receive_ms: i32,
) -> Result<(), u32> {
    // SAFETY: handle.0 là HINTERNET hợp lệ đang sống trong &Handle.
    let ok = unsafe { WinHttpSetTimeouts(handle.0, resolve_ms, connect_ms, send_ms, receive_ms) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn set_proxy(session: &Handle, proxy: &str) -> Result<(), u32> {
    let proxy_w = to_wide(proxy);
    let info = WinHttpProxyInfo {
        access_type: WINHTTP_ACCESS_TYPE_NAMED_PROXY,
        proxy: proxy_w.as_ptr(),
        proxy_bypass: null(),
    };
    let size = u32::try_from(std::mem::size_of::<WinHttpProxyInfo>()).unwrap_or(0);
    // SAFETY: session.0 là HINTERNET session hợp lệ; proxy_w và info sống suốt lệnh gọi đồng bộ và WinHttpSetOption sao chép chuỗi.
    let ok = unsafe {
        WinHttpSetOption(
            session.0,
            WINHTTP_OPTION_PROXY,
            (&info as *const WinHttpProxyInfo).cast::<c_void>(),
            size,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn connect(session: &Handle, host: &str, port: u16) -> Result<Handle, u32> {
    let host_w = to_wide(host);
    // SAFETY: session.0 hợp lệ; host_w kết thúc bằng NUL.
    let raw = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), port, 0) };
    if raw.is_null() {
        Err(last_error())
    } else {
        Ok(Handle(raw))
    }
}

pub fn open_request(
    conn: &Handle,
    verb: &str,
    path_and_query: &str,
    secure: bool,
) -> Result<Handle, u32> {
    let verb_w = to_wide(verb);
    let path_w = to_wide(path_and_query);
    let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
    // SAFETY: conn.0 hợp lệ; verb_w và path_w kết thúc bằng NUL; tham số còn lại là null mặc định.
    let raw = unsafe {
        WinHttpOpenRequest(
            conn.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        )
    };
    if raw.is_null() {
        Err(last_error())
    } else {
        Ok(Handle(raw))
    }
}

pub fn add_request_headers(req: &Handle, headers: &str) -> Result<(), u32> {
    if headers.is_empty() {
        return Ok(());
    }
    let wide = to_wide(headers);
    let len = u32::try_from(wide.len().saturating_sub(1)).unwrap_or(0);
    // SAFETY: req.0 là request handle hợp lệ chưa gửi; wide chứa chuỗi UTF-16 kết thúc bằng NUL dài len ký tự.
    let ok = unsafe {
        WinHttpAddRequestHeaders(
            req.0,
            wide.as_ptr(),
            len,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn send_request(req: &Handle) -> Result<(), u32> {
    // SAFETY: req.0 là request handle hợp lệ; không truyền thêm header hay body tuỳ chọn.
    let ok = unsafe { WinHttpSendRequest(req.0, null(), 0, null_mut(), 0, 0, 0) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn send_request_with_body(req: &Handle, body: &[u8]) -> Result<(), u32> {
    let Ok(len) = u32::try_from(body.len()) else {
        return Err(ERROR_INSUFFICIENT_BUFFER);
    };
    let ptr = if body.is_empty() {
        null_mut()
    } else {
        body.as_ptr().cast_mut().cast::<c_void>()
    };
    // SAFETY: req.0 là request handle hợp lệ; ptr trỏ tới slice body hợp lệ dài len byte suốt cuộc gọi đồng bộ và WinHTTP chỉ đọc buffer này để gửi payload.
    let ok = unsafe { WinHttpSendRequest(req.0, null(), 0, ptr, len, len, 0) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn receive_response(req: &Handle) -> Result<(), u32> {
    // SAFETY: req.0 đã gửi xong qua send_request và reserved phải là null.
    let ok = unsafe { WinHttpReceiveResponse(req.0, null_mut()) };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

pub fn query_status_code(req: &Handle) -> Result<u16, u32> {
    let mut status: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: status có kích thước bằng size (4 byte) khớp WINHTTP_QUERY_FLAG_NUMBER.
    let ok = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast::<c_void>(),
            &mut size,
            null_mut(),
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(u16::try_from(status).unwrap_or(0))
    }
}

pub fn query_raw_headers(req: &Handle) -> Result<String, u32> {
    let mut byte_len: u32 = 0;
    // SAFETY: Gọi lần 1 với buffer null để WinHTTP trả kích thước cần cấp phát vào byte_len.
    let ok = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            null_mut(),
            &mut byte_len,
            null_mut(),
        )
    };
    if ok != 0 {
        return Ok(String::new());
    }
    let err = last_error();
    if err != ERROR_INSUFFICIENT_BUFFER || byte_len == 0 {
        return Err(err);
    }

    let u16_cap = (byte_len as usize).div_ceil(2);
    let mut buf = vec![0u16; u16_cap];
    let mut actual_bytes = byte_len;
    // SAFETY: buf có dung lượng ít nhất byte_len byte; actual_bytes nhận số byte thực ghi.
    let ok2 = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_RAW_HEADERS_CRLF,
            null(),
            buf.as_mut_ptr().cast::<c_void>(),
            &mut actual_bytes,
            null_mut(),
        )
    };
    if ok2 == 0 {
        return Err(last_error());
    }
    let u16_len = (actual_bytes as usize / 2).min(buf.len());
    let slice = buf.get(..u16_len).unwrap_or(&[]);
    Ok(String::from_utf16_lossy(slice)
        .trim_end_matches('\0')
        .to_string())
}

pub fn read_data(req: &Handle, buf: &mut [u8]) -> Result<usize, u32> {
    let to_read = u32::try_from(buf.len()).unwrap_or(u32::MAX);
    let mut bytes_read: u32 = 0;
    // SAFETY: buf hợp lệ cho to_read byte ghi được và bytes_read trỏ tới biến stack u32.
    let ok = unsafe {
        WinHttpReadData(
            req.0,
            buf.as_mut_ptr().cast::<c_void>(),
            to_read,
            &mut bytes_read,
        )
    };
    if ok == 0 {
        Err(last_error())
    } else {
        Ok(bytes_read as usize)
    }
}
