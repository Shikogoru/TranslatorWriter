use tw_core::{Candidate, CandidateSet, Origin, TranslateError, TranslationRequest, Translator};

#[derive(Debug, Clone)]
pub struct FakeTranslator {
    count: usize,
    delay_ms: u64,
}

impl Default for FakeTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeTranslator {
    pub fn new() -> Self {
        Self {
            count: 3,
            delay_ms: 0,
        }
    }

    pub fn with_count(mut self, count: usize) -> Self {
        self.count = count.clamp(1, 3);
        self
    }

    // Chỉ lưu độ trễ mô phỏng cho test; không gọi thread::sleep.
    pub fn with_delay_ms(mut self, delay_ms: u64) -> Self {
        self.delay_ms = delay_ms;
        self
    }

    pub fn delay_ms(&self) -> u64 {
        self.delay_ms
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
