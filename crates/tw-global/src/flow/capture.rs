use tw_core::{detect_language, Language, TranslationRequest};
use tw_ui_win::candidate_bar::CandidateBar;

use super::{Flow, FlowState, Intent, AUTO_SKIP_HIDE_MS, HIDE_BAR_TIMER_ID, POLL_CLIP_TIMER_ID};
use crate::emit_log;
use crate::ffi::{self, Handle};
use crate::hook::KeyHook;
use crate::selection::{begin_capture, poll_capture, CapturePoll, CAPTURE_POLL_MS};

pub fn choose_intent(
    detected: Option<Language>,
    my_lang: Language,
    forced: Option<Intent>,
) -> Intent {
    match forced {
        Some(Intent::Read) => Intent::Read,
        Some(Intent::Reply) => Intent::Reply,
        None | Some(Intent::Ask) => {
            if detected == Some(my_lang) {
                Intent::Reply
            } else {
                Intent::Read
            }
        }
    }
}

pub fn choose_auto_intent(detected: Option<Language>, my_lang: Language) -> Option<Intent> {
    if detected == Some(my_lang) {
        None
    } else {
        Some(Intent::Read)
    }
}

impl Flow {
    pub(crate) fn start_capture(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        intent: Intent,
        anchor: (i32, i32),
        is_auto: bool,
    ) {
        self.dismiss(host, bar, hook);
        self.flush_pending_restore(host);
        let target_hwnd = ffi::get_foreground_window();
        self.epoch = self.epoch.next();
        let pending = begin_capture(host, target_hwnd, self.log);
        ffi::set_timer(host, POLL_CLIP_TIMER_ID, CAPTURE_POLL_MS);
        self.state = FlowState::Capturing {
            epoch: self.epoch,
            pending,
            intent,
            is_auto,
            anchor,
        };
    }

    pub(crate) fn poll_capture_step(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
    ) -> Option<TranslationRequest> {
        let FlowState::Capturing {
            epoch,
            pending,
            intent,
            is_auto,
            anchor,
        } = &mut self.state
        else {
            ffi::kill_timer(host, POLL_CLIP_TIMER_ID);
            return None;
        };
        let ep = *epoch;
        let cur_intent = *intent;
        let cur_is_auto = *is_auto;
        let cur_anchor = *anchor;
        let CapturePoll::Ready(res) = poll_capture(host, pending, self.log) else {
            return None;
        };
        ffi::kill_timer(host, POLL_CLIP_TIMER_ID);
        match res {
            Ok(selection) => {
                let detected = detect_language(&selection.text);
                let resolved = if cur_is_auto {
                    let Some(auto_intent) = choose_auto_intent(detected, self.my_lang) else {
                        emit_log(self.log, "auto skip my_lang");
                        hook.uninstall();
                        self.show_notice_at(
                            host,
                            bar,
                            self.my_lang,
                            cur_anchor,
                            "Văn bản tiếng Việt — Ctrl+Alt+Space để trả lời",
                        );
                        ffi::set_timer(host, HIDE_BAR_TIMER_ID, AUTO_SKIP_HIDE_MS);
                        return None;
                    };
                    auto_intent
                } else {
                    choose_intent(detected, self.my_lang, Some(cur_intent))
                };
                let req = self.build_request(ep, &selection.text, resolved, detected);
                self.state = FlowState::Translating {
                    epoch: ep,
                    selection,
                    intent: resolved,
                    anchor: cur_anchor,
                };
                Some(req)
            }
            Err(err) => {
                if cur_is_auto {
                    self.dismiss_with_reason(host, bar, hook, "");
                } else {
                    let target = self.target_for_intent(cur_intent);
                    self.finish_error(host, bar, hook, target, cur_anchor, &err.to_string());
                }
                None
            }
        }
    }
}
