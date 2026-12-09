use crate::document::{Document, Range};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment<'a> {
    pub range: Range,
    pub trimmed: Range,
    pub text: &'a str,
}

fn is_sentence_boundary(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '。' | '！' | '？' | '\n')
}

fn find_sentence_start(trimmed_raw: &str, base_start: usize) -> Option<usize> {
    let mut fallback = None;
    for (idx, ch) in trimmed_raw.char_indices().rev() {
        if !is_sentence_boundary(ch) {
            continue;
        }
        let after_boundary = idx + ch.len_utf8();
        let Some(after) = trimmed_raw.get(after_boundary..) else {
            continue;
        };
        let after_trimmed = after.trim_start();
        if after_trimmed.is_empty() {
            continue;
        }
        let start = base_start + after_boundary + (after.len() - after_trimmed.len());
        if after_trimmed.chars().any(|c| !is_sentence_boundary(c)) {
            return Some(start);
        }
        if fallback.is_none() {
            fallback = Some(start);
        }
    }
    fallback
}

pub fn extract_segment(doc: &Document, max_chars: usize) -> Option<Segment<'_>> {
    let preedit = doc.preedit()?;
    if max_chars == 0 || preedit.start >= preedit.end {
        return None;
    }
    let raw = doc.text().get(preedit.start..preedit.end)?;
    let trimmed_raw = raw.trim_end();
    if trimmed_raw.is_empty() {
        return None;
    }
    let trimmed_end = preedit.start + trimmed_raw.len();
    let mut seg_start = preedit.start;

    if trimmed_raw.chars().count() > max_chars {
        if let Some(boundary_start) = find_sentence_start(trimmed_raw, preedit.start) {
            seg_start = boundary_start;
        }
        let current = doc.text().get(seg_start..trimmed_end)?;
        let count = current.chars().count();
        if count > max_chars {
            if let Some((offset, _)) = current.char_indices().nth(count - max_chars) {
                seg_start += offset;
            }
        }
    }

    let text = doc.text().get(seg_start..trimmed_end)?;
    Some(Segment {
        range: Range {
            start: seg_start,
            end: preedit.end,
        },
        trimmed: Range {
            start: seg_start,
            end: trimmed_end,
        },
        text,
    })
}
