use std::path::{Path, PathBuf};

pub use tw_core::{normalize_hotkey, parse_hotkey};
use tw_core::{Language, LanguagePair, Settings, DEFAULT_DEBOUNCE_MS, DEFAULT_MAX_PREEDIT_CHARS};

pub const DEFAULT_FONT_PT: u32 = 12;
pub const DEFAULT_BAR_FONT_PT: u32 = 12;
pub const DEFAULT_HOTKEY: &str = "ctrl+space";
pub const DEFAULT_GLOBAL_HOTKEY: &str = "ctrl+alt+space";
pub const DEFAULT_QUIT_HOTKEY: &str = "ctrl+alt+q";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub source: Language,
    pub target: Language,
    pub my_lang: Language,
    pub partner_lang: Language,
    pub read_source: Option<Language>,
    pub debounce_ms: u32,
    pub font_pt: u32,
    pub bar_font_pt: u32,
    pub hotkey: String,
    pub global_hotkey: String,
    pub auto_on_select: bool,
    pub always_on_top: bool,
    pub fallback_enabled: bool,
    pub last_file: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let pair = Settings::default().pair;
        Self {
            source: pair.source,
            target: pair.target,
            my_lang: Language::Vi,
            partner_lang: Language::Zh,
            read_source: None,
            debounce_ms: DEFAULT_DEBOUNCE_MS,
            font_pt: DEFAULT_FONT_PT,
            bar_font_pt: DEFAULT_BAR_FONT_PT,
            hotkey: DEFAULT_HOTKEY.to_string(),
            global_hotkey: DEFAULT_GLOBAL_HOTKEY.to_string(),
            auto_on_select: true,
            always_on_top: false,
            fallback_enabled: false,
            last_file: None,
        }
    }
}

impl AppConfig {
    pub fn parse(input: &str) -> Self {
        Self::parse_with_warnings(input).0
    }

    pub fn parse_with_warnings(input: &str) -> (Self, Vec<String>) {
        let mut cfg = Self::default();
        let mut saw_source = None;
        let mut saw_target = None;
        let mut saw_my_lang = None;
        let mut saw_partner_lang = None;
        let mut warnings = Vec::new();

        for (idx, raw_line) in input
            .strip_prefix('\u{FEFF}')
            .unwrap_or(input)
            .lines()
            .enumerate()
        {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((raw_key, raw_val)) = line.split_once('=') else {
                warnings.push(format!("line {line_no}: missing '='"));
                continue;
            };
            let key = raw_key.trim();
            let val = raw_val.trim();
            match key {
                "source" => {
                    if let Some(lang) = Language::from_code(val) {
                        saw_source = Some(lang);
                    } else {
                        warnings.push(format!("line {line_no}: invalid source"));
                    }
                }
                "target" => {
                    if let Some(lang) = Language::from_code(val) {
                        saw_target = Some(lang);
                    } else {
                        warnings.push(format!("line {line_no}: invalid target"));
                    }
                }
                "my_lang" => {
                    if let Some(lang) = Language::from_code(val) {
                        saw_my_lang = Some(lang);
                    } else {
                        warnings.push(format!("line {line_no}: invalid my_lang"));
                    }
                }
                "partner_lang" => {
                    if let Some(lang) = Language::from_code(val) {
                        saw_partner_lang = Some(lang);
                    } else {
                        warnings.push(format!("line {line_no}: invalid partner_lang"));
                    }
                }
                "read_source" => {
                    if val.eq_ignore_ascii_case("auto") {
                        cfg.read_source = None;
                    } else if let Some(lang) = Language::from_code(val) {
                        cfg.read_source = Some(lang);
                    } else {
                        warnings.push(format!("line {line_no}: invalid read_source"));
                    }
                }
                "debounce_ms" => match val.parse::<u32>() {
                    Ok(ms) if (50..=5000).contains(&ms) => cfg.debounce_ms = ms,
                    _ => warnings.push(format!("line {line_no}: invalid debounce_ms")),
                },
                "font_pt" => match val.parse::<u32>() {
                    Ok(pt) if (8..=48).contains(&pt) => cfg.font_pt = pt,
                    _ => warnings.push(format!("line {line_no}: invalid font_pt")),
                },
                "bar_font_pt" => match val.parse::<u32>() {
                    Ok(pt) if (8..=16).contains(&pt) => cfg.bar_font_pt = pt,
                    _ => warnings.push(format!("line {line_no}: invalid bar_font_pt")),
                },
                "hotkey" => {
                    if parse_hotkey(val).is_some() {
                        cfg.hotkey = normalize_hotkey(val);
                    } else {
                        warnings.push(format!("line {line_no}: invalid hotkey"));
                    }
                }
                "global_hotkey" => {
                    if parse_hotkey(val).is_some() {
                        cfg.global_hotkey = normalize_hotkey(val);
                    } else {
                        warnings.push(format!("line {line_no}: invalid global_hotkey"));
                    }
                }
                "auto_on_select" => {
                    if val.eq_ignore_ascii_case("true") || val == "1" {
                        cfg.auto_on_select = true;
                    } else if val.eq_ignore_ascii_case("false") || val == "0" {
                        cfg.auto_on_select = false;
                    } else {
                        warnings.push(format!("line {line_no}: invalid auto_on_select"));
                    }
                }
                "auto_reply_on_select" | "reply_hotkey" => {}
                "always_on_top" => {
                    if val.eq_ignore_ascii_case("true") || val == "1" {
                        cfg.always_on_top = true;
                    } else if val.eq_ignore_ascii_case("false") || val == "0" {
                        cfg.always_on_top = false;
                    } else {
                        warnings.push(format!("line {line_no}: invalid always_on_top"));
                    }
                }
                "fallback_enabled" => {
                    if val.eq_ignore_ascii_case("true") || val == "1" {
                        cfg.fallback_enabled = true;
                    } else if val.eq_ignore_ascii_case("false") || val == "0" {
                        cfg.fallback_enabled = false;
                    } else {
                        warnings.push(format!("line {line_no}: invalid fallback_enabled"));
                    }
                }
                "last_file" => {
                    if !val.is_empty() {
                        cfg.last_file = Some(PathBuf::from(val));
                    }
                }
                _ => {
                    warnings.push(format!("line {line_no}: unknown key '{key}'"));
                }
            }
        }

        let mut pair = LanguagePair::new(cfg.source, cfg.target);
        match (saw_source, saw_target) {
            (Some(s), Some(t)) => pair = LanguagePair::new(s, t),
            (None, Some(t)) => {
                pair.set_target(t);
            }
            (Some(s), None) => {
                if s == pair.target {
                    pair.swap();
                } else {
                    pair.source = s;
                }
            }
            (None, None) => {}
        }
        cfg.source = pair.source;
        cfg.target = pair.target;
        cfg.my_lang = saw_my_lang.or(saw_target).unwrap_or(Language::Vi);
        cfg.partner_lang = saw_partner_lang.or(saw_source).unwrap_or(Language::Zh);
        (cfg, warnings)
    }

    pub fn serialize(&self) -> String {
        let read_source = self.read_source.map_or("auto", Language::google_code);
        let mut out = format!(
            "# Translator_writer config\nsource={}\ntarget={}\nmy_lang={}\npartner_lang={}\nread_source={read_source}\ndebounce_ms={}\nfont_pt={}\nbar_font_pt={}\nhotkey={}\nglobal_hotkey={}\nauto_on_select={}\nalways_on_top={}\nfallback_enabled={}\n",
            self.source.google_code(),
            self.target.google_code(),
            self.my_lang.google_code(),
            self.partner_lang.google_code(),
            self.debounce_ms,
            self.font_pt,
            self.bar_font_pt,
            self.hotkey,
            self.global_hotkey,
            self.auto_on_select,
            self.always_on_top,
            self.fallback_enabled,
        );
        if let Some(path) = &self.last_file {
            if let Some(s) = path.to_str() {
                if !s.is_empty() {
                    out.push_str(&format!("last_file={s}\n"));
                }
            }
        }
        out
    }

    pub fn to_settings(&self) -> Settings {
        Settings {
            pair: LanguagePair::new(self.source, self.target),
            debounce_ms: self.debounce_ms,
            max_preedit_chars: DEFAULT_MAX_PREEDIT_CHARS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigStamp {
    pub modified: Option<std::time::SystemTime>,
    pub len: u64,
}

impl ConfigStamp {
    pub fn from_path(path: &Path) -> std::io::Result<Self> {
        let meta = std::fs::metadata(path)?;
        Ok(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }

    pub fn changed(self, other: Self) -> bool {
        self.modified != other.modified || self.len != other.len
    }
}

pub fn parse_strict(input: &str) -> Result<AppConfig, String> {
    if input.trim().is_empty() {
        return Err("empty config".to_string());
    }
    let (cfg, warnings) = AppConfig::parse_with_warnings(input);
    if !warnings.is_empty() {
        return Err(warnings.join("; "));
    }
    if cfg.my_lang == cfg.partner_lang {
        return Err("my_lang equals partner_lang".to_string());
    }
    Ok(cfg)
}

pub fn config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    if appdata.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(appdata)
            .join("TranslatorWriter")
            .join("config.ini"),
    )
}

pub fn load_or_create_with_warnings() -> (AppConfig, Option<PathBuf>, Vec<String>) {
    let Some(path) = config_path() else {
        return (AppConfig::default(), None, Vec::new());
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        let (cfg, warnings) = AppConfig::parse_with_warnings(&raw);
        return (cfg, Some(path), warnings);
    }
    let cfg = AppConfig::default();
    if !path.exists() {
        let _ = save(&path, &cfg);
    }
    (cfg, Some(path), Vec::new())
}

pub fn save(path: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    crate::autosave::atomic_write(path, &cfg.serialize())
}

pub fn save_partner_lang(path: &Path, lang: Language) -> std::io::Result<()> {
    let mut cfg = std::fs::read_to_string(path)
        .map(|raw| AppConfig::parse(&raw))
        .unwrap_or_default();
    cfg.partner_lang = lang;
    save(path, &cfg)
}

#[allow(clippy::too_many_arguments)]
pub fn save_global_settings(
    path: &Path,
    my_lang: Language,
    partner_lang: Language,
    read_source: Option<Language>,
    auto_on_select: bool,
    always_on_top: bool,
    fallback_enabled: bool,
    bar_font_pt: u32,
) -> std::io::Result<()> {
    let mut cfg = std::fs::read_to_string(path)
        .map(|raw| AppConfig::parse(&raw))
        .unwrap_or_default();
    cfg.my_lang = my_lang;
    cfg.partner_lang = partner_lang;
    cfg.read_source = read_source;
    cfg.auto_on_select = auto_on_select;
    cfg.always_on_top = always_on_top;
    cfg.fallback_enabled = fallback_enabled;
    cfg.bar_font_pt = bar_font_pt.clamp(8, 16);
    save(path, &cfg)
}
