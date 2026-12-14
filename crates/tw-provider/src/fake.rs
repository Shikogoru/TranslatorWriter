use tw_core::{Candidate, CandidateSet, Origin, TranslateError, TranslationRequest, Translator};

#[derive(Debug, Clone)]
pub struct FakeTranslator {
    count: usize,
}

impl Default for FakeTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeTranslator {
    pub fn new() -> Self {
        Self { count: 3 }
    }
}

impl Translator for FakeTranslator {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        if !req.pair.is_valid() {
            return Err(TranslateError::Unsupported);
        }
        let items = (0..self.count)
            .map(|i| Candidate {
                text: format!("译〔{}〕{}", req.text, i + 1),
                origin: if i == 0 {
                    Origin::Primary
                } else {
                    Origin::Alternative
                },
            })
            .collect();
        Ok(CandidateSet::new(items))
    }
}
