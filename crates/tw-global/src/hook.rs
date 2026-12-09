use crate::ffi::{self, Handle, VK_1, VK_9, VK_ESCAPE, VK_RETURN, VK_TAB};

pub(crate) const WM_GLOBAL_KEY: u32 = ffi::WM_APP + 20;

const ACTION_COPY: usize = 1;
const ACTION_REPLACE: usize = 2;
const ACTION_CANCEL: usize = 3;
const ACTION_COPY_N: usize = 4;
const ACTION_REPLACE_N: usize = 5;
const ACTION_TAB_COPY: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Copy,
    Replace,
    Cancel,
    CopyN(usize),
    ReplaceN(usize),
}

pub fn action_for_key(vk: u32, shift: bool) -> Option<KeyAction> {
    match vk {
        VK_RETURN | VK_TAB => Some(if shift {
            KeyAction::Replace
        } else {
            KeyAction::Copy
        }),
        VK_ESCAPE => Some(KeyAction::Cancel),
        VK_1..=VK_9 => Some(KeyAction::CopyN((vk - VK_1) as usize)),
        _ => None,
    }
}

pub fn encode_action(action: KeyAction) -> (usize, isize) {
    match action {
        KeyAction::Copy => (ACTION_COPY, 0),
        KeyAction::Replace => (ACTION_REPLACE, 0),
        KeyAction::Cancel => (ACTION_CANCEL, 0),
        KeyAction::CopyN(idx) => (ACTION_COPY_N, idx as isize),
        KeyAction::ReplaceN(idx) => (ACTION_REPLACE_N, idx as isize),
    }
}

pub fn decode_key_event(w_param: usize, l_param: isize) -> Option<(KeyAction, &'static str)> {
    match w_param {
        ACTION_TAB_COPY => Some((KeyAction::Copy, "tab")),
        ACTION_COPY => Some((KeyAction::Copy, "copy")),
        ACTION_REPLACE => Some((KeyAction::Replace, "replace")),
        ACTION_CANCEL => Some((KeyAction::Cancel, "esc")),
        ACTION_COPY_N if l_param >= 0 => Some((KeyAction::CopyN(l_param as usize), "copy")),
        ACTION_REPLACE_N if l_param >= 0 => {
            Some((KeyAction::ReplaceN(l_param as usize), "replace"))
        }
        _ => None,
    }
}

fn decide_key(vk: u32, shift: bool) -> Option<(usize, isize)> {
    if vk == VK_TAB && !shift {
        return Some((ACTION_TAB_COPY, 0));
    }
    action_for_key(vk, shift).map(encode_action)
}

pub(crate) struct KeyHook {
    handle: Option<Handle>,
}

impl KeyHook {
    pub(crate) fn new() -> Self {
        Self { handle: None }
    }

    pub(crate) fn install(&mut self, host: Handle) {
        self.uninstall();
        if let Ok(hhk) = ffi::install_keyboard_hook(host, WM_GLOBAL_KEY, decide_key) {
            self.handle = Some(hhk);
        }
    }

    pub(crate) fn uninstall(&mut self) {
        if let Some(hhk) = self.handle.take() {
            ffi::uninstall_keyboard_hook(hhk);
        }
    }
}

impl Drop for KeyHook {
    fn drop(&mut self) {
        self.uninstall();
    }
}
