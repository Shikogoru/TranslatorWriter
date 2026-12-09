use super::{Session, SessionState};
use crate::effect::{CandidatesView, Effect};

impl Session {
    pub(super) fn commit(&mut self, index: usize) -> Vec<Effect> {
        let Some(cand_text) = self
            .candidates
            .as_ref()
            .and_then(|cs| cs.get(index))
            .map(|c| c.text.clone())
        else {
            return Vec::new();
        };
        let old_caret = self.document.caret();
        let seg_info = self.segment_info().and_then(|(r, trailing_punct)| {
            self.document
                .text()
                .get(r.start..r.end)
                .map(|t| (r, trailing_punct, t == cand_text))
        });
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        self.candidates = None;
        self.stale = false;
        self.state = SessionState::Idle;
        self.epoch = self.epoch.next();

        let mut effects = Vec::new();
        if was_pending {
            effects.push(Effect::Cancel(old_epoch));
        }
        if let Some((trimmed, trailing_punct, unchanged)) = seg_info {
            // Không tạo mục undo rỗng khi bản dịch trùng nguyên văn nguồn.
            if unchanged {
                self.document.set_preedit(None);
                self.anchor = self.document.caret();
                effects.push(Effect::Redraw { caret_moved: false });
                effects.push(Effect::HideCandidates);
            } else {
                self.document.replace_range(trimmed, &cand_text);
                if trailing_punct {
                    let tail_len = old_caret.saturating_sub(trimmed.end);
                    self.document
                        .set_caret(trimmed.start + cand_text.len() + tail_len);
                }
                self.document.set_preedit(None);
                self.anchor = self.document.caret();
                effects.push(Effect::Redraw { caret_moved: true });
                effects.push(Effect::ScrollCaretIntoView);
                effects.push(Effect::HideCandidates);
            }
        } else {
            self.document.set_preedit(None);
            self.anchor = self.document.caret();
            effects.push(Effect::HideCandidates);
        }
        effects
    }

    pub(super) fn move_highlight(&mut self, forward: bool) -> Vec<Effect> {
        let Some(cs) = self.candidates.as_mut() else {
            return Vec::new();
        };
        let changed = if forward {
            cs.select_next()
        } else {
            cs.select_prev()
        };
        if changed {
            vec![Effect::ShowCandidates(CandidatesView {
                items: cs.items.clone(),
                highlight: cs.highlight,
                stale: self.stale,
            })]
        } else {
            Vec::new()
        }
    }

    pub(super) fn dismiss(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, false, true);
        effects
    }

    pub(super) fn reset_pending_and_bar(
        &mut self,
        effects: &mut Vec<Effect>,
        cancel_composing: bool,
        always_bump_epoch: bool,
    ) {
        let old_epoch = self.epoch;
        let had_preedit = self.document.preedit().is_some();
        let was_pending = self.state == SessionState::Pending;
        let was_active = matches!(self.state, SessionState::Composing | SessionState::Pending);
        let had_bar = self.candidates.take().is_some();

        self.document.set_preedit(None);
        self.stale = false;
        self.state = SessionState::Idle;
        if always_bump_epoch || had_preedit || was_active || had_bar {
            self.epoch = self.epoch.next();
        }
        if (cancel_composing && was_active) || (!cancel_composing && was_pending) {
            effects.push(Effect::Cancel(old_epoch));
        }
        if had_bar {
            effects.push(Effect::HideCandidates);
        }
    }
}
