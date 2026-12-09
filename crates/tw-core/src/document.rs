#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
struct UndoEntry {
    start: usize,
    before: String,
    after: String,
    caret_before: usize,
    caret_after: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Document {
    text: String,
    caret: usize,
    selection: Option<Range>,
    preedit: Option<Range>,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn set_caret(&mut self, pos: usize) -> bool {
        if pos <= self.text.len() && self.text.is_char_boundary(pos) {
            self.caret = pos;
            self.selection = None;
            true
        } else {
            false
        }
    }

    pub fn insert_str(&mut self, s: &str) {
        if let Some(sel) = self.selection.take() {
            if let Some(before) = self.text.get(sel.start..sel.end).map(str::to_string) {
                let old_caret = self.caret;
                let caret_after = sel.start + s.len();
                self.text.replace_range(sel.start..sel.end, s);
                self.undo_stack.push(UndoEntry {
                    start: sel.start,
                    before,
                    after: s.to_string(),
                    caret_before: old_caret,
                    caret_after,
                });
                self.redo_stack.clear();
                self.caret = caret_after;
                return;
            }
        }
        if s.is_empty() || !self.text.is_char_boundary(self.caret) {
            return;
        }
        let caret = self.caret;
        let caret_after = caret + s.len();
        self.text.insert_str(caret, s);
        self.undo_stack.push(UndoEntry {
            start: caret,
            before: String::new(),
            after: s.to_string(),
            caret_before: caret,
            caret_after,
        });
        self.redo_stack.clear();
        self.caret = caret_after;
    }

    pub fn replace_range(&mut self, range: Range, s: &str) {
        let Some(slice) = self.text.get(range.start..range.end) else {
            return;
        };
        if slice == s {
            self.selection = None;
            return;
        }
        let before = slice.to_string();
        // Undo sau commit đặt caret về cuối đoạn nguồn theo interaction.md §6.
        let caret_before = range.start + before.len();
        let caret_after = range.start + s.len();
        self.text.replace_range(range.start..range.end, s);
        self.undo_stack.push(UndoEntry {
            start: range.start,
            before,
            after: s.to_string(),
            caret_before,
            caret_after,
        });
        self.redo_stack.clear();
        self.caret = caret_after;
        self.selection = None;
    }

    pub fn delete_range(&mut self, range: Range) {
        if range.start >= range.end {
            return;
        }
        let Some(before) = self.text.get(range.start..range.end).map(str::to_string) else {
            return;
        };
        let caret_before = self.caret;
        self.text.replace_range(range.start..range.end, "");
        self.undo_stack.push(UndoEntry {
            start: range.start,
            before,
            after: String::new(),
            caret_before,
            caret_after: range.start,
        });
        self.redo_stack.clear();
        self.caret = range.start;
        self.selection = None;
    }

    pub fn preedit(&self) -> Option<Range> {
        self.preedit
    }

    pub fn selection(&self) -> Option<Range> {
        self.selection
    }

    pub fn set_selection(&mut self, range: Option<Range>) {
        self.selection =
            range.filter(|r| r.start < r.end && self.text.get(r.start..r.end).is_some());
    }

    pub fn select_all(&mut self) {
        if self.text.is_empty() {
            self.selection = None;
            self.caret = 0;
        } else {
            self.selection = Some(Range {
                start: 0,
                end: self.text.len(),
            });
            self.caret = self.text.len();
        }
    }

    pub fn load_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.caret = 0;
        self.selection = None;
        self.preedit = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn set_preedit(&mut self, range: Option<Range>) {
        self.preedit = range.filter(|r| self.text.get(r.start..r.end).is_some());
    }

    pub fn undo(&mut self) -> bool {
        let Some(entry) = self.undo_stack.pop() else {
            return false;
        };
        let Some(end) = entry.start.checked_add(entry.after.len()) else {
            return false;
        };
        if self.text.get(entry.start..end).is_none() {
            return false;
        }
        self.text.replace_range(entry.start..end, &entry.before);
        self.caret = entry.caret_before;
        self.selection = None;
        self.preedit = None;
        self.redo_stack.push(entry);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(entry) = self.redo_stack.pop() else {
            return false;
        };
        let Some(end) = entry.start.checked_add(entry.before.len()) else {
            return false;
        };
        if self.text.get(entry.start..end).is_none() {
            return false;
        }
        self.text.replace_range(entry.start..end, &entry.after);
        self.caret = entry.caret_after;
        self.selection = None;
        self.preedit = None;
        self.undo_stack.push(entry);
        true
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}
