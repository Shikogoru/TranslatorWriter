use std::time::{Duration, Instant};

use tw_ui_win::Rect;

use crate::ffi::{self, Handle};

pub const WM_MOUSE_DOWN: u32 = ffi::WM_APP + 31;
pub const WM_MOUSE_UP: u32 = ffi::WM_APP + 32;
pub const DRAG_THRESHOLD_PX: i32 = 8;
pub const AUTO_COOLDOWN_MS: u64 = 1_500;
pub const ANCHOR_RECENT_MS: u64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseUpAction {
    Ignore,
    Start,
    DismissThenStart,
}

pub fn decide_mouse_up(
    auto: bool,
    drag_ok: bool,
    bar_visible: bool,
    cooling: bool,
) -> MouseUpAction {
    if !auto || !drag_ok || cooling {
        return MouseUpAction::Ignore;
    }
    if bar_visible {
        MouseUpAction::DismissThenStart
    } else {
        MouseUpAction::Start
    }
}

pub fn decode_point(w_param: usize, l_param: isize) -> (i32, i32) {
    (w_param as isize as i32, l_param as i32)
}

pub fn is_drag(down: (i32, i32), up: (i32, i32)) -> bool {
    let dx = i64::from(up.0) - i64::from(down.0);
    let dy = i64::from(up.1) - i64::from(down.1);
    let threshold = i64::from(DRAG_THRESHOLD_PX);
    dx * dx + dy * dy >= threshold * threshold
}

pub fn point_in_rect(pt: (i32, i32), rect: Rect) -> bool {
    pt.0 >= rect.left && pt.0 < rect.right && pt.1 >= rect.top && pt.1 < rect.bottom
}

pub fn resolve_hotkey_anchor(
    last_up: Option<(i32, i32, Instant)>,
    now: Instant,
    cursor: (i32, i32),
) -> (i32, i32) {
    if let Some((x, y, at)) = last_up {
        if now.saturating_duration_since(at) < Duration::from_millis(ANCHOR_RECENT_MS) {
            return (x, y);
        }
    }
    cursor
}

pub struct MouseHook {
    handle: Option<Handle>,
}

impl MouseHook {
    pub fn new() -> Self {
        Self { handle: None }
    }

    pub fn install(&mut self, host: Handle) -> bool {
        if self.handle.is_some() {
            return true;
        }
        match ffi::install_mouse_hook(host, WM_MOUSE_DOWN, WM_MOUSE_UP) {
            Ok(hook) => {
                self.handle = Some(hook);
                true
            }
            Err(_) => false,
        }
    }

    pub fn uninstall(&mut self) {
        if let Some(hook) = self.handle.take() {
            ffi::uninstall_mouse_hook(hook);
        }
    }
}

impl Default for MouseHook {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        self.uninstall();
    }
}
