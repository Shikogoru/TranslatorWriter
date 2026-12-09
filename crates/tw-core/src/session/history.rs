use super::{Session, SessionState};
use crate::document::Range;
use crate::effect::{CandidatesView, Effect};

impl Session {
    pub(super) fn adjust_anchor_for_replace(
        &mut self,
        start: usize,
        old_end: usize,
        new_len: usize,
    ) {
        if old_end == start {
            // Chỉ dịch anchor khi chèn chặt trước anchor, tránh kéo anchor theo gõ mới ngay sau commit.
            if self.anchor > start {
                self.anchor = self.anchor.saturating_add(new_len);
            }
        } else if self.anchor >= old_end {
            self.anchor = self.anchor - (old_end - start) + new_len;
        } else if self.anchor > start {
            self.anchor = start + new_len;
        }
    }

    pub(super) fn segment_range(&self) -> Option<Range> {
        self.segment_info().map(|(range, _)| range)
    }

    pub(super) fn segment_info(&self) -> Option<(Range, bool)> {
        let max_chars = self.settings.max_preedit_chars;
        let caret = self.document.caret();
        let text = self.document.text();
        if max_chars == 0 || caret == 0 {
            return None;
        }
        let before = text.get(..caret)?;

        let mut run_start = caret;
        let mut has_boundary = false;
        for (idx, ch) in before.char_indices().rev() {
            if is_sentence_boundary(ch) {
                has_boundary = true;
                run_start = idx;
            } else if ch.is_whitespace() {
                run_start = idx;
            } else {
                break;
            }
        }

        let (limit, trailing_punct) = if has_boundary {
            (run_start, true)
        } else {
            (caret, false)
        };
        if limit == 0 {
            return None;
        }

        let before_limit = text.get(..limit)?;
        let start0 = before_limit
            .char_indices()
            .rev()
            .find(|&(_, ch)| is_sentence_boundary(ch))
            .map_or(0, |(idx, ch)| idx + ch.len_utf8());

        let anchor = self.anchor.min(text.len());
        let mut start = if caret >= anchor && text.is_char_boundary(anchor) {
            start0.max(anchor)
        } else {
            start0
        };
        if limit <= start {
            return None;
        }

        let raw = text.get(start..limit)?;
        let trimmed_end = start + raw.trim_end().len();
        if trimmed_end <= start {
            return None;
        }
        let leading = text.get(start..trimmed_end)?;
        start += leading.len() - leading.trim_start().len();
        if start >= trimmed_end {
            return None;
        }

        let seg = text.get(start..trimmed_end)?;
        let count = seg.chars().count();
        if count > max_chars {
            if let Some((offset, _)) = seg.char_indices().nth(count - max_chars) {
                start += offset;
            }
        }
        Some((
            Range {
                start,
                end: trimmed_end,
            },
            trailing_punct,
        ))
    }

    pub(super) fn sync_preedit(&mut self, effects: &mut Vec<Effect>, keep_stale: bool) {
        if let Some(range) = self.segment_range() {
            self.document.set_preedit(Some(range));
            self.state = SessionState::Composing;
            if keep_stale {
                if let Some(cs) = self.candidates.as_mut() {
                    self.stale = true;
                    cs.highlight = 0;
                    effects.push(Effect::ShowCandidates(CandidatesView {
                        items: cs.items.clone(),
                        highlight: 0,
                        stale: true,
                    }));
                }
            }
            effects.push(Effect::Deadline {
                epoch: self.epoch,
                after_ms: self.settings.debounce_ms,
            });
        } else {
            self.document.set_preedit(None);
            self.state = SessionState::Idle;
            if self.candidates.take().is_some() {
                self.stale = false;
                effects.push(Effect::HideCandidates);
            }
        }
    }

    pub(super) fn apply_history(&mut self, is_undo: bool) -> Vec<Effect> {
        let applied = if is_undo {
            self.document.undo()
        } else {
            self.document.redo()
        };
        if !applied {
            return Vec::new();
        }
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        let had_bar = self.candidates.take().is_some();
        self.stale = false;
        // Neo tại caret sau undo/redo để không tự bật lại thanh cho đoạn vừa hoàn nguyên.
        self.anchor = self.document.caret();
        self.epoch = self.epoch.next();

        let mut effects = vec![
            Effect::Redraw { caret_moved: true },
            Effect::ScrollCaretIntoView,
        ];
        if was_pending {
            effects.push(Effect::Cancel(old_epoch));
        }
        if had_bar {
            effects.push(Effect::HideCandidates);
        }
        self.sync_preedit(&mut effects, false);
        effects
    }
}

fn is_sentence_boundary(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '。' | '！' | '？' | '\n')
}
