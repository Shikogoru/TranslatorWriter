#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Vi,
    En,
    Ja,
    Ko,
    Zh,
}

impl Language {
    pub fn google_code(self) -> &'static str {
        match self {
            Self::Vi => "vi",
            Self::En => "en",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Zh => "zh-CN",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "vi" => Some(Self::Vi),
            "en" => Some(Self::En),
            "ja" => Some(Self::Ja),
            "ko" => Some(Self::Ko),
            "zh-CN" | "zh-cn" => Some(Self::Zh),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LanguagePair {
    pub source: Language,
    pub target: Language,
}

impl LanguagePair {
    pub fn new(source: Language, target: Language) -> Self {
        let target = if source == target {
            match source {
                Language::Zh => Language::Vi,
                _ => Language::Zh,
            }
        } else {
            target
        };
        Self { source, target }
    }

    pub fn is_valid(self) -> bool {
        self.source != self.target
    }

    pub fn set_target(&mut self, target: Language) -> bool {
        if target == self.source {
            self.source = self.target;
            self.target = target;
            true
        } else {
            self.target = target;
            false
        }
    }

    pub fn swap(&mut self) {
        std::mem::swap(&mut self.source, &mut self.target);
    }
}
