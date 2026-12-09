use std::env;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP_LOG_FILES: usize = 7;

struct LogState {
    log_dir: PathBuf,
}

static LOGGER: OnceLock<Mutex<LogState>> = OnceLock::new();

pub fn format_log_filename(year: i32, month: u32, day: u32) -> String {
    format!("tw-{year:04}{month:02}{day:02}.log")
}

fn is_valid_log_filename(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 15
        && name.starts_with("tw-")
        && name.ends_with(".log")
        && bytes[3..11].iter().all(u8::is_ascii_digit)
}

pub fn files_to_prune(entries: &[String], keep: usize) -> Vec<String> {
    let mut matched: Vec<String> = entries
        .iter()
        .filter(|name| is_valid_log_filename(name))
        .cloned()
        .collect();
    matched.sort();
    if matched.len() <= keep {
        return Vec::new();
    }
    let excess = matched.len() - keep;
    matched.into_iter().take(excess).collect()
}

pub fn default_log_dir() -> Option<PathBuf> {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("TranslatorWriter").join("logs"))
}

// Thuật toán civil_from_days của Howard Hinnant để đổi UNIX epoch sang YYYY-MM-DD (pure std).
fn utc_datetime_now() -> (i32, u32, u32, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if month <= 2 { 1 } else { 0 }) as i32;
    (year, month, day, hour, min, sec)
}

fn prune_old_logs(log_dir: &Path) {
    let Ok(rd) = fs::read_dir(log_dir) else {
        return;
    };
    let mut names = Vec::new();
    for entry in rd.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_string());
            }
        }
    }
    for old in files_to_prune(&names, KEEP_LOG_FILES) {
        let _ = fs::remove_file(log_dir.join(old));
    }
}

pub fn init() {
    let Some(log_dir) = default_log_dir() else {
        return;
    };
    if fs::create_dir_all(&log_dir).is_err() {
        return;
    }
    prune_old_logs(&log_dir);
    let _ = LOGGER.set(Mutex::new(LogState { log_dir }));
}

pub fn write_log(level: &str, args: fmt::Arguments<'_>) {
    let Some(cell) = LOGGER.get() else {
        return;
    };
    let Ok(guard) = cell.lock() else {
        return;
    };
    let (year, month, day, hour, min, sec) = utc_datetime_now();
    let path = guard.log_dir.join(format_log_filename(year, month, day));
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = writeln!(
        file,
        "{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02} [{level}] {args}"
    );
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logging::write_log("INFO", format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logging::write_log("WARN", format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logging::write_log("ERROR", format_args!($($arg)*))
    };
}
