use tw_ui_win::candidate_bar::CandidateBar;

use super::{Flow, FlowState, Intent, RESTORE_CLIP_DELAY_MS, RESTORE_CLIP_TIMER_ID};
use crate::ffi::{self, Handle};
use crate::hook::{KeyAction, KeyHook};
use crate::selection::restore_prev;
use crate::{emit_log, inject};

pub fn should_restore_after(action: KeyAction) -> bool {
    matches!(action, KeyAction::Replace | KeyAction::ReplaceN(_))
}

pub fn resolve_action_is_replace(intent: Intent, action: KeyAction) -> bool {
    if matches!(action, KeyAction::ReplaceN(_)) {
        return matches!(intent, Intent::Reply);
    }
    matches!(
        (intent, action),
        (Intent::Read | Intent::Ask, KeyAction::Replace) | (Intent::Reply, KeyAction::Copy)
    )
}

impl Flow {
    pub(crate) fn on_bar_click(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        idx: usize,
    ) {
        let FlowState::Ready { intent, .. } = &self.state else {
            return;
        };
        match intent {
            Intent::Reply => {
                emit_log(self.log, &format!("bar click idx={idx} action=replace"));
                self.on_action_with_reason(host, bar, hook, KeyAction::ReplaceN(idx), "replace");
            }
            Intent::Read | Intent::Ask => {
                emit_log(self.log, &format!("bar click idx={idx} action=copy"));
                self.on_action_with_reason(host, bar, hook, KeyAction::CopyN(idx), "copy");
            }
        }
    }

    pub(crate) fn on_action_with_reason(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        action: KeyAction,
        copy_reason: &str,
    ) {
        let FlowState::Ready {
            selection,
            candidates,
            intent,
            anchor,
        } = &self.state
        else {
            if matches!(self.state, FlowState::ShowingError) && action == KeyAction::Cancel {
                self.dismiss_with_reason(host, bar, hook, "esc");
            }
            return;
        };
        let cur_intent = *intent;
        let err_anchor = *anchor;
        let chosen_idx = match action {
            KeyAction::Copy | KeyAction::Replace => 0,
            KeyAction::CopyN(idx) | KeyAction::ReplaceN(idx) => {
                if idx >= candidates.items.len() {
                    return;
                }
                idx
            }
            KeyAction::Cancel => {
                self.dismiss_with_reason(host, bar, hook, "esc");
                return;
            }
        };
        let chosen_text = candidates.items[chosen_idx].text.clone();
        let target_hwnd = selection.target_hwnd;
        let prev_clipboard = selection.prev_clipboard.clone();
        let prev_known = selection.prev_known;

        let do_replace = resolve_action_is_replace(cur_intent, action);
        let hide_reason = if do_replace {
            "replace"
        } else if matches!(action, KeyAction::Replace) {
            "copy"
        } else {
            copy_reason
        };
        let target = self.target_for_intent(cur_intent);
        self.dismiss_with_reason(host, bar, hook, hide_reason);
        if do_replace {
            if ffi::get_foreground_window() != target_hwnd {
                self.show_notice_at(host, bar, target, err_anchor, "mất vùng chọn");
                return;
            }
            if !ffi::set_clipboard_text(host, &chosen_text) {
                self.show_notice_at(host, bar, target, err_anchor, "không ghi được clipboard");
                return;
            }
            inject::send_ctrl_v();
            if prev_known {
                self.pending_restore = Some(prev_clipboard);
                ffi::set_timer(host, RESTORE_CLIP_TIMER_ID, RESTORE_CLIP_DELAY_MS);
            }
        } else if !ffi::set_clipboard_text(host, &chosen_text) {
            self.show_notice_at(host, bar, target, err_anchor, "không ghi được clipboard");
        }
    }

    pub(crate) fn on_restore_timer(&mut self, host: Handle) {
        ffi::kill_timer(host, RESTORE_CLIP_TIMER_ID);
        if let Some(prev) = self.pending_restore.take() {
            restore_prev(host, prev.as_deref());
        }
    }

    pub(crate) fn flush_pending_restore(&mut self, host: Handle) {
        if let Some(prev) = self.pending_restore.take() {
            ffi::kill_timer(host, RESTORE_CLIP_TIMER_ID);
            restore_prev(host, prev.as_deref());
        }
    }
}
