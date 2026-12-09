use std::fmt;
use std::time::Instant;

use crate::ffi::{self, ClipboardRead, Handle};
use crate::{emit_log, inject};

pub const MAX_SELECTION_CHARS: usize = 400;
pub(crate) const CAPTURE_POLL_MS: u32 = 10;
const CAPTURE_TIMEOUT_MS: u32 = 600;
const RETRY_CTRL_C_MS: u128 = 150;
const RETRY_CTRL_INSERT_MS: u128 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectError {
    NoSelection,
    TooLong,
}

impl fmt::Display for SelectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSelection => f.write_str("không có vùng chọn"),
            Self::TooLong => f.write_str("vùng chọn quá 400 ký tự"),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Selection {
    pub text: String,
    pub target_hwnd: Handle,
    pub prev_clipboard: Option<String>,
    pub prev_known: bool,
}

pub(crate) struct PendingCapture {
    pub target_hwnd: Handle,
    pub prev_clipboard: Option<String>,
    pub prev_known: bool,
    pub seq0: u32,
    pub started_at: Instant,
    sent_ctrl_c_2: bool,
    sent_ctrl_insert: bool,
}

pub(crate) enum CapturePoll {
    Pending,
    Ready(Result<Selection, SelectError>),
}

pub fn prepare_text(raw: &str) -> Result<String, SelectError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SelectError::NoSelection);
    }
    if trimmed.chars().count() > MAX_SELECTION_CHARS {
        return Err(SelectError::TooLong);
    }
    Ok(trimmed.to_string())
}

pub(crate) fn begin_capture(
    owner: Handle,
    target_hwnd: Handle,
    log: Option<fn(&str)>,
) -> PendingCapture {
    let (prev_clipboard, prev_known) = match ffi::save_clipboard_text(owner) {
        ClipboardRead::Text(text) => (text, true),
        ClipboardRead::Busy => (None, false),
    };
    let prev_len = match &prev_clipboard {
        Some(text) => text.chars().count().to_string(),
        None => "none".to_string(),
    };
    emit_log(
        log,
        &format!(
            "capture start prev_len={prev_len} target={:#x}",
            target_hwnd as usize
        ),
    );
    let seq0 = ffi::get_clipboard_sequence_number();
    let ok = inject::send_ctrl_c();
    let seq_after = ffi::get_clipboard_sequence_number();
    emit_log(
        log,
        &format!("capture send ctrl+c #1 ok={ok} seq={seq_after}"),
    );
    PendingCapture {
        target_hwnd,
        prev_clipboard,
        prev_known,
        seq0,
        started_at: Instant::now(),
        sent_ctrl_c_2: false,
        sent_ctrl_insert: false,
    }
}

fn restore_pending(owner: Handle, pending: &PendingCapture) {
    if pending.prev_known {
        restore_prev(owner, pending.prev_clipboard.as_deref());
    }
}

pub(crate) fn poll_capture(
    owner: Handle,
    pending: &mut PendingCapture,
    log: Option<fn(&str)>,
) -> CapturePoll {
    let elapsed_ms = pending.started_at.elapsed().as_millis();
    let timed_out = elapsed_ms >= u128::from(CAPTURE_TIMEOUT_MS);
    let seq_now = ffi::get_clipboard_sequence_number();
    if seq_now != pending.seq0 {
        match ffi::try_get_clipboard_text(owner) {
            ClipboardRead::Text(Some(raw_text)) => match prepare_text(&raw_text) {
                Ok(text) => {
                    restore_pending(owner, pending);
                    emit_log(
                        log,
                        &format!("capture result ok len={}", text.chars().count()),
                    );
                    return CapturePoll::Ready(Ok(Selection {
                        text,
                        target_hwnd: pending.target_hwnd,
                        prev_clipboard: pending.prev_clipboard.clone(),
                        prev_known: pending.prev_known,
                    }));
                }
                Err(SelectError::TooLong) => {
                    restore_pending(owner, pending);
                    emit_log(log, "capture result err=TooLong");
                    return CapturePoll::Ready(Err(SelectError::TooLong));
                }
                Err(SelectError::NoSelection) if !timed_out => {
                    return CapturePoll::Pending;
                }
                Err(SelectError::NoSelection) => {
                    restore_pending(owner, pending);
                    emit_log(log, "capture result err=NoSelection");
                    return CapturePoll::Ready(Err(SelectError::NoSelection));
                }
            },
            ClipboardRead::Text(None) | ClipboardRead::Busy if !timed_out => {
                return CapturePoll::Pending;
            }
            ClipboardRead::Text(None) | ClipboardRead::Busy => {
                restore_pending(owner, pending);
                emit_log(log, "capture result err=NoSelection");
                return CapturePoll::Ready(Err(SelectError::NoSelection));
            }
        }
    }
    if !pending.sent_ctrl_c_2 && elapsed_ms >= RETRY_CTRL_C_MS {
        pending.sent_ctrl_c_2 = true;
        let ok = inject::send_ctrl_c();
        let seq_after = ffi::get_clipboard_sequence_number();
        emit_log(
            log,
            &format!("capture send ctrl+c #2 ok={ok} seq={seq_after}"),
        );
    } else if !pending.sent_ctrl_insert && elapsed_ms >= RETRY_CTRL_INSERT_MS {
        pending.sent_ctrl_insert = true;
        let ok = inject::send_ctrl_insert();
        let seq_after = ffi::get_clipboard_sequence_number();
        emit_log(
            log,
            &format!("capture send ctrl+insert ok={ok} seq={seq_after}"),
        );
    }
    if timed_out {
        emit_log(log, "capture result err=NoSelection");
        return CapturePoll::Ready(Err(SelectError::NoSelection));
    }
    CapturePoll::Pending
}

pub(crate) fn abort_capture(owner: Handle, pending: &PendingCapture) {
    if pending.prev_known && ffi::get_clipboard_sequence_number() != pending.seq0 {
        restore_prev(owner, pending.prev_clipboard.as_deref());
    }
}

pub(crate) fn restore_prev(owner: Handle, prev: Option<&str>) {
    match prev {
        Some(text) => {
            ffi::set_clipboard_text(owner, text);
        }
        None => ffi::empty_clipboard(owner),
    }
}
