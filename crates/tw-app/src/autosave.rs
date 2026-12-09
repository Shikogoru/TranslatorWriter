use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn sidecar_path(file_path: Option<&Path>, appdata_dir: &Path) -> PathBuf {
    match file_path {
        Some(path) => {
            let mut os = path.as_os_str().to_os_string();
            os.push(".tw-autosave");
            PathBuf::from(os)
        }
        None => appdata_dir
            .join("TranslatorWriter")
            .join("autosave")
            .join("untitled.txt"),
    }
}

pub fn default_sidecar_path(file_path: Option<&Path>) -> Option<PathBuf> {
    env::var_os("APPDATA").map(|dir| sidecar_path(file_path, Path::new(&dir)))
}

pub fn should_recover(original: Option<&Path>, sidecar: &Path) -> bool {
    let Ok(sidecar_meta) = fs::metadata(sidecar) else {
        return false;
    };
    if !sidecar_meta.is_file() {
        return false;
    }
    let Some(orig) = original else {
        return true;
    };
    let Ok(orig_meta) = fs::metadata(orig) else {
        return true;
    };
    match (sidecar_meta.modified(), orig_meta.modified()) {
        (Ok(s_time), Ok(o_time)) => s_time > o_time,
        _ => false,
    }
}

pub fn atomic_write(target: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_os: OsString = target.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    fs::write(&tmp_path, content.as_bytes())?;
    if let Err(first_err) = fs::rename(&tmp_path, target) {
        if target.exists() {
            fs::remove_file(target)?;
            if let Err(err) = fs::rename(&tmp_path, target) {
                let _ = fs::remove_file(&tmp_path);
                return Err(err);
            }
        } else {
            let _ = fs::remove_file(&tmp_path);
            return Err(first_err);
        }
    }
    Ok(())
}

pub fn read_sidecar(sidecar: &Path) -> Option<String> {
    let raw = fs::read_to_string(sidecar).ok()?;
    let stripped = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    Some(stripped.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn delete_sidecar(sidecar: &Path) {
    let _ = fs::remove_file(sidecar);
}
