use std::ptr::null_mut;

use super::{to_wide, Handle, Lpcwstr};

const HKEY_CURRENT_USER: Handle = 0x8000_0001usize as Handle;
const KEY_QUERY_VALUE: u32 = 0x0001;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hkey: Handle,
        sub_key: Lpcwstr,
        options: u32,
        sam_desired: u32,
        phk_result: *mut Handle,
    ) -> i32;
    fn RegSetValueExW(
        hkey: Handle,
        value_name: Lpcwstr,
        reserved: u32,
        dw_type: u32,
        data: *const u8,
        cb_data: u32,
    ) -> i32;
    fn RegDeleteValueW(hkey: Handle, value_name: Lpcwstr) -> i32;
    fn RegQueryValueExW(
        hkey: Handle,
        value_name: Lpcwstr,
        reserved: *mut u32,
        dw_type: *mut u32,
        data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegCloseKey(hkey: Handle) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleFileNameW(module: Handle, filename: *mut u16, size: u32) -> u32;
}

struct RegKey(Handle);

impl Drop for RegKey {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 là HKEY hợp lệ được mở bởi RegOpenKeyExW.
            unsafe {
                RegCloseKey(self.0);
            }
            self.0 = null_mut();
        }
    }
}

fn open_hkcu(subkey: &str, access: u32) -> Result<RegKey, i32> {
    let subkey_w = to_wide(subkey);
    let mut key: Handle = null_mut();
    // SAFETY: HKEY_CURRENT_USER là root key cố định; subkey_w NUL-terminated.
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, access, &mut key) };
    if rc == ERROR_SUCCESS {
        Ok(RegKey(key))
    } else {
        Err(rc)
    }
}

pub fn current_exe_path() -> Option<String> {
    let mut buf = vec![0u16; 1024];
    loop {
        let cap = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: Truyền null lấy đường dẫn exe tiến trình hiện tại vào buf dài cap ký tự UTF-16.
        let len = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), cap) } as usize;
        if len == 0 {
            return None;
        }
        if len < buf.len() {
            let slice = buf.get(..len)?;
            return Some(String::from_utf16_lossy(slice));
        }
        if buf.len() >= 32_768 {
            return None;
        }
        buf.resize(buf.len() * 2, 0);
    }
}

pub fn reg_query_hkcu_sz(subkey: &str, name: &str) -> Option<String> {
    let key = open_hkcu(subkey, KEY_QUERY_VALUE).ok()?;
    let name_w = to_wide(name);
    let mut ty: u32 = 0;
    let mut byte_len: u32 = 0;
    // SAFETY: Gọi lần 1 với data null để lấy kích thước byte cần thiết.
    let rc = unsafe {
        RegQueryValueExW(
            key.0,
            name_w.as_ptr(),
            null_mut(),
            &mut ty,
            null_mut(),
            &mut byte_len,
        )
    };
    if rc != ERROR_SUCCESS || ty != REG_SZ || byte_len == 0 {
        return None;
    }
    let u16_len = (byte_len as usize).div_ceil(2);
    let mut buf = vec![0u16; u16_len];
    let mut actual = byte_len;
    // SAFETY: buf chứa đủ byte_len byte; RegQueryValueExW ghi chuỗi UTF-16 REG_SZ vào buf.
    let rc2 = unsafe {
        RegQueryValueExW(
            key.0,
            name_w.as_ptr(),
            null_mut(),
            &mut ty,
            buf.as_mut_ptr().cast::<u8>(),
            &mut actual,
        )
    };
    if rc2 != ERROR_SUCCESS || ty != REG_SZ {
        return None;
    }
    let count = (actual as usize / 2).min(buf.len());
    let slice = buf.get(..count)?;
    Some(
        String::from_utf16_lossy(slice)
            .trim_end_matches('\0')
            .to_string(),
    )
}

pub fn reg_set_hkcu_sz(subkey: &str, name: &str, value: &str) -> Result<(), i32> {
    let key = open_hkcu(subkey, KEY_SET_VALUE)?;
    let name_w = to_wide(name);
    let val_w = to_wide(value);
    let Ok(cb_data) = u32::try_from(std::mem::size_of_val(val_w.as_slice())) else {
        return Err(ERROR_FILE_NOT_FOUND);
    };
    // SAFETY: key.0 là HKEY hợp lệ; val_w NUL-terminated có kích thước cb_data byte.
    let rc = unsafe {
        RegSetValueExW(
            key.0,
            name_w.as_ptr(),
            0,
            REG_SZ,
            val_w.as_ptr().cast::<u8>(),
            cb_data,
        )
    };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(rc)
    }
}

pub fn reg_delete_hkcu_value(subkey: &str, name: &str) -> Result<(), i32> {
    let key = match open_hkcu(subkey, KEY_SET_VALUE) {
        Ok(k) => k,
        Err(ERROR_FILE_NOT_FOUND) => return Ok(()),
        Err(err) => return Err(err),
    };
    let name_w = to_wide(name);
    // SAFETY: key.0 là HKEY hợp lệ; xoá value tên name_w nếu có.
    let rc = unsafe { RegDeleteValueW(key.0, name_w.as_ptr()) };
    if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(rc)
    }
}
