use crate::ffi;

pub const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub const VALUE_NAME: &str = "TranslatorWriter";

pub fn autostart_command(exe_path: &str) -> String {
    let trimmed = exe_path.trim().trim_matches('"').trim();
    format!("\"{trimmed}\"")
}

pub fn is_enabled() -> bool {
    ffi::reg_query_hkcu_sz(RUN_SUBKEY, VALUE_NAME).is_some_and(|val| !val.trim().is_empty())
}

pub fn set_enabled(enable: bool) -> Result<(), i32> {
    if enable {
        let exe = ffi::current_exe_path().ok_or(2)?;
        let cmd = autostart_command(&exe);
        ffi::reg_set_hkcu_sz(RUN_SUBKEY, VALUE_NAME, &cmd)
    } else {
        ffi::reg_delete_hkcu_value(RUN_SUBKEY, VALUE_NAME)
    }
}
