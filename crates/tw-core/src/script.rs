use crate::language::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptClass {
    Latin,
    Han,
    Kana,
    Hangul,
    Common,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub start: usize,
    pub end: usize,
    pub class: ScriptClass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CjkContext {
    Zh,
    Ja,
    Ko,
}

pub fn script_of(ch: char) -> ScriptClass {
    let code = u32::from(ch);
    match code {
        0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F | 0x1E00..=0x1EFF => ScriptClass::Latin,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF => ScriptClass::Han,
        0x3040..=0x30FF | 0x31F0..=0x31FF => ScriptClass::Kana,
        0xAC00..=0xD7AF | 0x1100..=0x11FF => ScriptClass::Hangul,
        _ => ScriptClass::Common,
    }
}

pub fn runs_of(text: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (idx, ch) in text.char_indices() {
        let end = idx + ch.len_utf8();
        let raw_class = script_of(ch);
        // Common kéo dài run đang mở; nếu đứng đầu đoạn thì neo vào Latin.
        match runs.last_mut() {
            Some(last) if raw_class == ScriptClass::Common || raw_class == last.class => {
                last.end = end;
            }
            _ => {
                let class = if raw_class == ScriptClass::Common {
                    ScriptClass::Latin
                } else {
                    raw_class
                };
                runs.push(Run {
                    start: idx,
                    end,
                    class,
                });
            }
        }
    }
    runs
}

pub fn cjk_context(paragraph: &str) -> CjkContext {
    let mut has_hangul = false;
    for ch in paragraph.chars() {
        match script_of(ch) {
            ScriptClass::Kana => return CjkContext::Ja,
            ScriptClass::Hangul => has_hangul = true,
            _ => {}
        }
    }
    if has_hangul {
        CjkContext::Ko
    } else {
        CjkContext::Zh
    }
}

const UNACCENTED_VI_TOKENS: &[&str] = &[
    "khong", "nguoi", "phai", "duoc", "cua", "toi", "ban", "chung", "anh", "em", "chi", "con",
    "nay", "do", "thi", "ma", "khi", "de", "ra", "vao", "len", "xuong", "rat", "qua", "cung",
    "nhu", "deu", "voi", "mot", "hai", "ba", "gi", "roi", "nua", "dang",
];

fn has_unaccented_vi_token(text: &str) -> bool {
    text.split(|ch: char| !ch.is_ascii_alphabetic())
        .filter(|tok| !tok.is_empty())
        .any(|tok| {
            let lower = tok.to_ascii_lowercase();
            UNACCENTED_VI_TOKENS.contains(&lower.as_str())
        })
}

fn is_vietnamese_diacritic(ch: char) -> bool {
    matches!(u32::from(ch), 0x1EA0..=0x1EF9)
        || matches!(
            ch,
            'ă' | 'Ă' | 'â' | 'Â' | 'đ' | 'Đ' | 'ê' | 'Ê' | 'ô' | 'Ô' | 'ơ' | 'Ơ' | 'ư' | 'Ư'
        )
}

pub fn detect_language(text: &str) -> Option<Language> {
    let mut has_kana = false;
    let mut has_han = false;
    let mut has_vi = false;
    let mut has_latin = false;
    for ch in text.chars() {
        match script_of(ch) {
            ScriptClass::Hangul => return Some(Language::Ko),
            ScriptClass::Kana => has_kana = true,
            ScriptClass::Han => has_han = true,
            ScriptClass::Latin => {
                has_latin = true;
                if is_vietnamese_diacritic(ch) {
                    has_vi = true;
                }
            }
            ScriptClass::Common => {}
        }
    }
    if has_kana {
        Some(Language::Ja)
    } else if has_han {
        Some(Language::Zh)
    } else if has_vi || (has_latin && has_unaccented_vi_token(text)) {
        Some(Language::Vi)
    } else if has_latin {
        Some(Language::En)
    } else {
        None
    }
}
