use crate::candidate::Candidate;
use crate::language::LanguagePair;
use crate::ports::TranslateError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Epoch(pub u64);

impl Epoch {
    pub fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationRequest {
    pub epoch: Epoch,
    pub text: String,
    pub pair: LanguagePair,
    pub detect_source: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatesView {
    pub items: Vec<Candidate>,
    pub highlight: usize,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusMessage {
    Translating,
    PairSwapped,
    Error(TranslateError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Redraw { caret_moved: bool },
    ShowCandidates(CandidatesView),
    HideCandidates,
    Translate(TranslationRequest),
    Cancel(Epoch),
    Deadline { epoch: Epoch, after_ms: u32 },
    Status(StatusMessage),
    ScrollCaretIntoView,
}
