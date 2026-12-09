use crate::language::{Language, LanguagePair};

pub const DEFAULT_DEBOUNCE_MS: u32 = 250;
pub const DEFAULT_MAX_PREEDIT_CHARS: usize = 400;

const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub pair: LanguagePair,
    pub debounce_ms: u32,
    pub max_preedit_chars: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pair: LanguagePair::new(Language::Vi, Language::Zh),
            debounce_ms: DEFAULT_DEBOUNCE_MS,
            max_preedit_chars: DEFAULT_MAX_PREEDIT_CHARS,
        }
    }
}

fn parse_key_token(token: &str) -> Option<u32> {
    if token == "space" {
        return Some(0x20);
    }
    if token.len() == 1 {
        let b = token.as_bytes()[0];
        if b.is_ascii_lowercase() {
            return Some(u32::from(b.to_ascii_uppercase()));
        }
        if b.is_ascii_digit() {
            return Some(u32::from(b));
        }
        return None;
    }
    let fn_num = token.strip_prefix('f')?;
    if fn_num.starts_with('0') {
        return None;
    }
    let n: u32 = fn_num.parse().ok()?;
    if (1..=12).contains(&n) {
        Some(0x70 + (n - 1))
    } else {
        None
    }
}

pub fn parse_hotkey(input: &str) -> Option<(u32, u32)> {
    let mut mods: u32 = 0;
    let mut key: Option<u32> = None;
    for raw in input.split('+') {
        let part = raw.trim().to_ascii_lowercase();
        if part.is_empty() {
            return None;
        }
        let mod_bit = match part.as_str() {
            "ctrl" => Some(MOD_CONTROL),
            "alt" => Some(MOD_ALT),
            "shift" => Some(MOD_SHIFT),
            "win" => Some(MOD_WIN),
            _ => None,
        };
        if let Some(bit) = mod_bit {
            if (mods & bit) != 0 {
                return None;
            }
            mods |= bit;
        } else {
            if key.is_some() {
                return None;
            }
            key = Some(parse_key_token(&part)?);
        }
    }
    if mods == 0 {
        return None;
    }
    Some((mods, key?))
}

fn key_name(vk: u32) -> Option<String> {
    match vk {
        0x20 => Some("space".to_string()),
        0x41..=0x5A => Some(char::from((vk as u8).to_ascii_lowercase()).to_string()),
        0x30..=0x39 => Some(char::from(vk as u8).to_string()),
        0x70..=0x7B => Some(format!("f{}", vk - 0x70 + 1)),
        _ => None,
    }
}

pub fn normalize_hotkey(input: &str) -> String {
    let Some((mods, vk)) = parse_hotkey(input) else {
        return String::new();
    };
    let Some(key) = key_name(vk) else {
        return String::new();
    };
    let mut parts: Vec<String> = [
        (MOD_CONTROL, "ctrl"),
        (MOD_ALT, "alt"),
        (MOD_SHIFT, "shift"),
        (MOD_WIN, "win"),
    ]
    .iter()
    .filter(|&&(bit, _)| (mods & bit) != 0)
    .map(|&(_, label)| label.to_string())
    .collect();
    parts.push(key);
    parts.join("+")
}
