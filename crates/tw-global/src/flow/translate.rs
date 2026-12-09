use tw_core::{
    CandidateSet, CandidatesView, Epoch, Language, LanguagePair, TranslateError, TranslationRequest,
};
use tw_ui_win::candidate_bar::CandidateBar;

use super::bar_bridge::bar_geometry_for_anchor;
use super::{Flow, FlowState, Intent, BAR_AUTO_HIDE_MS, HIDE_BAR_TIMER_ID};
use crate::emit_log;
use crate::ffi::{self, Handle};
use crate::hook::KeyHook;

pub fn is_same_text(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl Flow {
    pub(super) fn build_request(
        &mut self,
        ep: Epoch,
        text: &str,
        intent: Intent,
        detected: Option<Language>,
    ) -> TranslationRequest {
        match intent {
            Intent::Read | Intent::Ask => {
                if let Some(src) = self.read_source {
                    emit_log(
                        self.log,
                        &format!(
                            "read detect src={} partner={}",
                            src.google_code(),
                            self.partner_lang.google_code()
                        ),
                    );
                    return TranslationRequest {
                        epoch: ep,
                        text: text.to_string(),
                        pair: LanguagePair {
                            source: src,
                            target: self.my_lang,
                        },
                        detect_source: false,
                    };
                }
                if let Some(lang) = detected.filter(|&l| l != self.my_lang) {
                    self.partner_lang = lang;
                    if let Some(cb) = self.persist_partner.as_ref() {
                        cb(lang);
                    }
                }
                let src_code = detected.map_or("none", Language::google_code);
                emit_log(
                    self.log,
                    &format!(
                        "read detect src={src_code} partner={}",
                        self.partner_lang.google_code()
                    ),
                );
                TranslationRequest {
                    epoch: ep,
                    text: text.to_string(),
                    pair: LanguagePair {
                        source: self.partner_lang,
                        target: self.my_lang,
                    },
                    detect_source: true,
                }
            }
            Intent::Reply => {
                let pair = self.reply_pair();
                let (src, dst) = (pair.source.google_code(), pair.target.google_code());
                emit_log(self.log, &format!("reply {src}->{dst} target={dst}"));
                TranslationRequest {
                    epoch: ep,
                    text: text.to_string(),
                    pair,
                    detect_source: false,
                }
            }
        }
    }

    pub(crate) fn on_translation(
        &mut self,
        host: Handle,
        bar: &mut CandidateBar,
        hook: &mut KeyHook,
        ep: Epoch,
        result: Result<CandidateSet, TranslateError>,
    ) {
        let FlowState::Translating {
            epoch,
            selection,
            intent,
            anchor,
        } = &self.state
        else {
            return;
        };
        if *epoch != ep {
            return;
        }
        let selection = selection.clone();
        let cur_intent = *intent;
        let cur_anchor = *anchor;
        let target = self.target_for_intent(cur_intent);
        match result {
            Ok(candidates) if !candidates.items.is_empty() => {
                if is_same_text(&candidates.items[0].text, &selection.text) {
                    emit_log(self.log, "skip same text");
                    self.dismiss_with_reason(host, bar, hook, "");
                    return;
                }
                let view = CandidatesView {
                    items: candidates.items.clone(),
                    highlight: 0,
                    stale: false,
                };
                let (clamped, caret, work, dpi) = bar_geometry_for_anchor(cur_anchor);
                emit_log(self.log, &format!("anchor x={} y={}", clamped.0, clamped.1));
                self.sync_bar_dpi(bar, dpi, work);
                // Chỉ cài keyboard hook khi thanh thực sự mở để không can thiệp phím lúc bình thường.
                hook.install(host);
                bar.show(&view, target, caret, work);
                self.record_bar_show();
                ffi::set_timer(host, HIDE_BAR_TIMER_ID, BAR_AUTO_HIDE_MS);
                self.state = FlowState::Ready {
                    selection,
                    candidates,
                    intent: cur_intent,
                    anchor: cur_anchor,
                };
            }
            Ok(_) => {
                self.finish_error(host, bar, hook, target, cur_anchor, "không có bản dịch");
            }
            Err(err) => {
                self.finish_error(host, bar, hook, target, cur_anchor, &err.to_string());
            }
        }
    }
}
