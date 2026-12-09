use super::{Session, SessionState};
use crate::document::Range;
use crate::effect::{Effect, Epoch};
use crate::keymap::Mode;

impl Session {
    pub fn on_char(&mut self, ch: char) -> Vec<Effect> {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let caret = self.document.caret();
        let (rep_start, rep_end) = self
            .document
            .selection()
            .map_or((caret, caret), |sel| (sel.start, sel.end));

        if self.mode == Mode::Off {
            self.document.insert_str(s);
            self.adjust_anchor_for_replace(rep_start, rep_end, s.len());
            return vec![
                Effect::Redraw { caret_moved: true },
                Effect::ScrollCaretIntoView,
            ];
        }

        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        self.document.insert_str(s);
        self.adjust_anchor_for_replace(rep_start, rep_end, s.len());
        self.epoch = self.epoch.next();

        let mut effects = vec![
            Effect::Redraw { caret_moved: true },
            Effect::ScrollCaretIntoView,
        ];
        if was_pending {
            effects.push(Effect::Cancel(old_epoch));
        }
        self.sync_preedit(&mut effects, true);
        effects
    }

    pub fn on_caret_move(&mut self, pos: usize) -> Vec<Effect> {
        let old_caret = self.document.caret();
        let old_preedit = self.document.preedit();
        if !self.document.set_caret(pos) {
            return Vec::new();
        }
        let moved = pos != old_caret;
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        let had_bar = self.candidates.take().is_some();
        self.stale = false;

        let mut effects = Vec::new();
        if was_pending {
            effects.push(Effect::Cancel(old_epoch));
        }
        if had_bar {
            effects.push(Effect::HideCandidates);
        }

        if moved && self.mode == Mode::Translate {
            self.epoch = self.epoch.next();
            self.sync_preedit(&mut effects, false);
        } else {
            if had_bar || was_pending {
                self.epoch = self.epoch.next();
            }
            self.document.set_preedit(None);
            self.state = SessionState::Idle;
        }

        if moved || self.document.preedit() != old_preedit {
            effects.push(Effect::Redraw { caret_moved: moved });
        }
        if moved {
            effects.push(Effect::ScrollCaretIntoView);
        }
        effects
    }

    pub fn set_selection(&mut self, range: Option<Range>) -> Vec<Effect> {
        self.document.set_selection(range);
        let mut effects = vec![Effect::Redraw { caret_moved: false }];
        self.reset_pending_and_bar(&mut effects, true, false);
        effects
    }

    pub fn set_selection_range(&mut self, anchor: usize, focus: usize) -> Vec<Effect> {
        let old_caret = self.document.caret();
        if !self.document.set_caret(focus) {
            return Vec::new();
        }
        let range = if anchor < focus {
            Some(Range {
                start: anchor,
                end: focus,
            })
        } else if focus < anchor {
            Some(Range {
                start: focus,
                end: anchor,
            })
        } else {
            None
        };
        self.document.set_selection(range);
        let mut effects = vec![
            Effect::Redraw {
                caret_moved: focus != old_caret,
            },
            Effect::ScrollCaretIntoView,
        ];
        self.reset_pending_and_bar(&mut effects, true, false);
        effects
    }

    pub fn select_all(&mut self) -> Vec<Effect> {
        self.document.select_all();
        let mut effects = vec![Effect::Redraw { caret_moved: false }];
        self.reset_pending_and_bar(&mut effects, true, false);
        effects
    }

    pub fn insert_text(&mut self, text: &str) -> Vec<Effect> {
        if text.is_empty() && self.document.selection().is_none() {
            return Vec::new();
        }
        let caret = self.document.caret();
        let (rep_start, rep_end) = self
            .document
            .selection()
            .map_or((caret, caret), |sel| (sel.start, sel.end));
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        let had_bar = self.candidates.take().is_some();
        self.stale = false;

        self.document.insert_str(text);
        self.adjust_anchor_for_replace(rep_start, rep_end, text.len());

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
        self.epoch = self.epoch.next();
        if self.mode == Mode::Translate {
            self.sync_preedit(&mut effects, false);
        } else {
            self.document.set_preedit(None);
            self.state = SessionState::Idle;
        }
        effects
    }

    pub(super) fn insert_boundary_str(&mut self, s: &str) -> Vec<Effect> {
        let caret = self.document.caret();
        let (rep_start, rep_end) = self
            .document
            .selection()
            .map_or((caret, caret), |sel| (sel.start, sel.end));
        self.document.insert_str(s);
        self.adjust_anchor_for_replace(rep_start, rep_end, s.len());
        self.anchor = self.anchor.max(self.document.caret());
        let mut effects = vec![
            Effect::Redraw { caret_moved: true },
            Effect::ScrollCaretIntoView,
        ];
        self.reset_pending_and_bar(&mut effects, false, true);
        effects
    }

    pub(super) fn backspace(&mut self) -> Vec<Effect> {
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        if let Some(sel) = self.document.selection() {
            let old_caret = self.document.caret();
            self.document.delete_range(sel);
            self.adjust_anchor_for_replace(sel.start, sel.end, 0);
            return self.after_delete(old_epoch, was_pending, self.document.caret() != old_caret);
        }
        let caret = self.document.caret();
        let Some(before) = self.document.text().get(..caret) else {
            return Vec::new();
        };
        let Some((prev_start, _)) = before.char_indices().next_back() else {
            return Vec::new();
        };
        self.document.delete_range(Range {
            start: prev_start,
            end: caret,
        });
        self.adjust_anchor_for_replace(prev_start, caret, 0);
        self.after_delete(old_epoch, was_pending, true)
    }

    pub(super) fn delete(&mut self) -> Vec<Effect> {
        let old_epoch = self.epoch;
        let was_pending = self.state == SessionState::Pending;
        if let Some(sel) = self.document.selection() {
            let old_caret = self.document.caret();
            self.document.delete_range(sel);
            self.adjust_anchor_for_replace(sel.start, sel.end, 0);
            return self.after_delete(old_epoch, was_pending, self.document.caret() != old_caret);
        }
        let caret = self.document.caret();
        let Some(after) = self.document.text().get(caret..) else {
            return Vec::new();
        };
        let Some(ch) = after.chars().next() else {
            return Vec::new();
        };
        let next_end = caret.saturating_add(ch.len_utf8());
        self.document.delete_range(Range {
            start: caret,
            end: next_end,
        });
        self.adjust_anchor_for_replace(caret, next_end, 0);
        self.after_delete(old_epoch, was_pending, false)
    }

    fn after_delete(
        &mut self,
        old_epoch: Epoch,
        was_pending: bool,
        caret_moved: bool,
    ) -> Vec<Effect> {
        let mut effects = vec![Effect::Redraw { caret_moved }, Effect::ScrollCaretIntoView];
        if self.mode == Mode::Off {
            return effects;
        }
        self.epoch = self.epoch.next();
        if was_pending {
            effects.push(Effect::Cancel(old_epoch));
        }
        self.sync_preedit(&mut effects, true);
        effects
    }

    pub(super) fn move_left(&mut self) -> Vec<Effect> {
        let caret = self.document.caret();
        let target = self
            .document
            .text()
            .get(..caret)
            .and_then(|s| s.char_indices().next_back())
            .map_or(0, |(idx, _)| idx);
        self.on_caret_move(target)
    }

    pub(super) fn move_right(&mut self) -> Vec<Effect> {
        let caret = self.document.caret();
        let target = self
            .document
            .text()
            .get(caret..)
            .and_then(|s| s.chars().next())
            .map_or(caret, |ch| caret.saturating_add(ch.len_utf8()));
        self.on_caret_move(target)
    }

    pub fn move_up(&mut self) -> Vec<Effect> {
        if let Some(sel) = self.document.selection() {
            return self.on_caret_move(sel.start);
        }
        let caret = self.document.caret();
        let text = self.document.text();
        let before = text.get(..caret).unwrap_or("");
        let cur_line_start = before.rfind('\n').map_or(0, |i| i + 1);
        if cur_line_start == 0 {
            return Vec::new();
        }
        let col = before
            .get(cur_line_start..)
            .map_or(0, |s| s.chars().count());
        let prev_end = cur_line_start - 1;
        let prev_line_start = text
            .get(..prev_end)
            .and_then(|s| s.rfind('\n'))
            .map_or(0, |i| i + 1);
        let prev_line = text.get(prev_line_start..prev_end).unwrap_or("");
        let rel = prev_line
            .char_indices()
            .nth(col)
            .map_or(prev_line.len(), |(idx, _)| idx);
        self.on_caret_move(prev_line_start + rel)
    }

    pub fn move_down(&mut self) -> Vec<Effect> {
        if let Some(sel) = self.document.selection() {
            return self.on_caret_move(sel.end);
        }
        let caret = self.document.caret();
        let text = self.document.text();
        let after = text.get(caret..).unwrap_or("");
        let Some(rel_nl) = after.find('\n') else {
            return Vec::new();
        };
        let cur_line_start = text
            .get(..caret)
            .and_then(|s| s.rfind('\n'))
            .map_or(0, |i| i + 1);
        let col = text
            .get(cur_line_start..caret)
            .map_or(0, |s| s.chars().count());
        let next_line_start = caret + rel_nl + 1;
        let next_tail = text.get(next_line_start..).unwrap_or("");
        let next_line_len = next_tail.find('\n').unwrap_or(next_tail.len());
        let next_line = next_tail.get(..next_line_len).unwrap_or("");
        let rel = next_line
            .char_indices()
            .nth(col)
            .map_or(next_line.len(), |(idx, _)| idx);
        self.on_caret_move(next_line_start + rel)
    }

    pub(super) fn move_home(&mut self) -> Vec<Effect> {
        let caret = self.document.caret();
        let target = self
            .document
            .text()
            .get(..caret)
            .and_then(|s| s.rfind('\n'))
            .map_or(0, |idx| idx.saturating_add(1));
        self.on_caret_move(target)
    }

    pub(super) fn move_end(&mut self) -> Vec<Effect> {
        let caret = self.document.caret();
        let target = self
            .document
            .text()
            .get(caret..)
            .and_then(|s| s.find('\n'))
            .map_or(self.document.len(), |rel| caret.saturating_add(rel));
        self.on_caret_move(target)
    }
}
