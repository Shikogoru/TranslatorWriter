use std::cell::RefCell;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tw_core::{LanguagePair, Session};

use crate::ffi::{
    ask_save_changes, ask_yes_no, invalidate_rect, open_file_dialog, save_file_dialog,
    show_error_box, Hwnd, SaveChoice,
};
use crate::window::WindowState;

pub trait AppHooks {
    fn on_pair_change(&mut self, _pair: LanguagePair) {}
    fn on_file_change(&mut self, _old_path: Option<&Path>, _new_path: &Path) {}
    fn on_autosave(&mut self, _path: Option<&Path>, _text: &str) {}
    fn check_recovery(&mut self, _path: Option<&Path>) -> Option<String> {
        None
    }
    fn discard_autosave(&mut self, _path: Option<&Path>) {}
    fn log_info(&mut self, _msg: &str) {}
    fn log_warn(&mut self, _msg: &str) {}
}

pub fn prompt_recovery(hwnd: Hwnd) -> bool {
    ask_yes_no(hwnd, "TranslatorInput", "Khôi phục bản tự lưu?")
}

pub fn format_title(path: Option<&Path>, dirty: bool, missing_fonts: bool) -> String {
    let base = path
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("TranslatorInput");
    let mut title = base.to_string();
    if dirty {
        title.push_str(" *");
    }
    if missing_fonts {
        title.push_str(" [⚠ thiếu font]");
    }
    title
}

pub fn load_utf8(path: &Path) -> Result<String, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("Không đọc được file: {e}"))?;
    let stripped = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    Ok(stripped.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn save_utf8(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("Không ghi được file: {e}"))
}

pub fn save_or_save_as(hwnd: Hwnd, current: Option<&Path>, text: &str) -> Option<PathBuf> {
    let target = match current {
        Some(p) => p.to_path_buf(),
        None => save_file_dialog(hwnd, None)?,
    };
    if let Err(err) = save_utf8(&target, text) {
        show_error_box(hwnd, "Lỗi lưu file", &err);
        return None;
    }
    Some(target)
}

pub fn confirm_discard_or_save(
    hwnd: Hwnd,
    current: Option<&Path>,
    text: &str,
    dirty: bool,
) -> Option<(Option<PathBuf>, bool)> {
    if !dirty {
        return Some((current.map(Path::to_path_buf), false));
    }
    let label = current
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("tài liệu chưa lưu");
    match ask_save_changes(hwnd, label) {
        SaveChoice::Yes => save_or_save_as(hwnd, current, text).map(|p| (Some(p), true)),
        SaveChoice::No => Some((current.map(Path::to_path_buf), false)),
        SaveChoice::Cancel => None,
    }
}

pub fn open_with_dialog(
    hwnd: Hwnd,
    current: Option<&Path>,
    text: &str,
    dirty: bool,
) -> Option<(PathBuf, String)> {
    confirm_discard_or_save(hwnd, current, text, dirty)?;
    let chosen = open_file_dialog(hwnd)?;
    match load_utf8(&chosen) {
        Ok(content) => Some((chosen, content)),
        Err(err) => {
            show_error_box(hwnd, "Lỗi mở file", &err);
            None
        }
    }
}

pub fn load_initial_file(
    hwnd: Hwnd,
    initial_file: Option<PathBuf>,
    session: &mut Session,
) -> Option<PathBuf> {
    let path = initial_file?;
    match std::fs::metadata(&path) {
        Ok(_) => match load_utf8(&path) {
            Ok(content) => {
                session.load_text(&content);
                Some(path)
            }
            Err(err) => {
                show_error_box(hwnd, "Lỗi mở file", &err);
                None
            }
        },
        Err(err) if err.kind() == ErrorKind::NotFound => Some(path),
        Err(err) => {
            show_error_box(hwnd, "Lỗi mở file", &format!("Không đọc được file: {err}"));
            None
        }
    }
}

pub(crate) fn open_file_action(state: &mut WindowState, hwnd: Hwnd) {
    let text = state.session.document().text().to_string();
    let Some((path, content)) =
        open_with_dialog(hwnd, state.file_path.as_deref(), &text, state.dirty)
    else {
        return;
    };
    let old_path = state.file_path.take();
    state.session.load_text(&content);
    state.file_path = Some(path.clone());
    state.dirty = false;
    state.scroll_x = 0;
    state.scroll_y = 0;
    state.layout_dirty = true;
    state.ensure_layout();
    state.update_title(hwnd);
    if let Some(hooks) = state.hooks.as_mut() {
        hooks.on_file_change(old_path.as_deref(), &path);
    }
    invalidate_rect(hwnd, None);
}

pub(crate) fn save_file_action(state: &mut WindowState, hwnd: Hwnd) -> bool {
    let text = state.session.document().text();
    let Some(saved_path) = save_or_save_as(hwnd, state.file_path.as_deref(), text) else {
        return false;
    };
    let old_path = state.file_path.replace(saved_path.clone());
    state.dirty = false;
    state.update_title(hwnd);
    if let Some(hooks) = state.hooks.as_mut() {
        hooks.on_file_change(old_path.as_deref(), &saved_path);
    }
    true
}

pub(crate) fn handle_close_action(state: &mut WindowState, hwnd: Hwnd) -> bool {
    state.autosave_if_dirty();
    let old_path = state.file_path.clone();
    let text = state.session.document().text();
    let Some((saved_path, did_save)) =
        confirm_discard_or_save(hwnd, old_path.as_deref(), text, state.dirty)
    else {
        return false;
    };
    if did_save {
        if let Some(new_path) = saved_path {
            state.file_path = Some(new_path.clone());
            if let Some(hooks) = state.hooks.as_mut() {
                hooks.on_file_change(old_path.as_deref(), &new_path);
            }
        }
    } else if state.dirty {
        if let Some(hooks) = state.hooks.as_mut() {
            hooks.discard_autosave(old_path.as_deref());
        }
    }
    true
}

pub(crate) fn run_startup_recovery(shared: &Rc<RefCell<WindowState>>, hwnd: Hwnd) {
    let (path, recovered) = {
        let mut st = shared.borrow_mut();
        let path = st.file_path.clone();
        let recovered = st
            .hooks
            .as_mut()
            .and_then(|h| h.check_recovery(path.as_deref()));
        (path, recovered)
    };
    let Some(text) = recovered else {
        return;
    };
    let accept = prompt_recovery(hwnd);
    let mut st = shared.borrow_mut();
    if accept {
        st.session.load_text(&text);
        st.dirty = true;
        st.scroll_x = 0;
        st.scroll_y = 0;
        st.layout_dirty = true;
        st.ensure_layout();
        st.update_title(hwnd);
        invalidate_rect(hwnd, None);
    } else if let Some(hooks) = st.hooks.as_mut() {
        hooks.discard_autosave(path.as_deref());
    }
}
