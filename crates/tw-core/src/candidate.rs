#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Primary,
    Alternative,
    Dictionary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateSet {
    pub items: Vec<Candidate>,
    pub highlight: usize,
}

impl CandidateSet {
    pub fn new(items: Vec<Candidate>) -> Self {
        Self {
            items,
            highlight: 0,
        }
    }

    pub fn select_next(&mut self) -> bool {
        if self.highlight < self.items.len().saturating_sub(1) {
            self.highlight += 1;
            true
        } else {
            false
        }
    }

    pub fn select_prev(&mut self) -> bool {
        if self.items.is_empty() || self.highlight == 0 {
            false
        } else {
            self.highlight -= 1;
            true
        }
    }

    pub fn get(&self, index: usize) -> Option<&Candidate> {
        self.items.get(index)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
