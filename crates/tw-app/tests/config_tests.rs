use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use tw_app::config::{
    normalize_hotkey, parse_hotkey, parse_strict, save_global_settings, save_partner_lang,
    AppConfig, ConfigStamp,
};
use tw_core::Language;

#[test]
fn config_parse_full() {
    let ini = "\
# user settings
source = en
target = ja
debounce_ms = 320
font_pt = 14
hotkey = Ctrl+Alt+T
";
    let cfg = AppConfig::parse(ini);
    assert_eq!(cfg.source, Language::En);
    assert_eq!(cfg.target, Language::Ja);
    assert_eq!(cfg.debounce_ms, 320);
    assert_eq!(cfg.font_pt, 14);
    assert_eq!(cfg.hotkey, "ctrl+alt+t");
}

#[test]
fn config_parse_missing_keys() {
    let cfg = AppConfig::parse("target=ja\n");
    assert_eq!(cfg.source, Language::Vi);
    assert_eq!(cfg.target, Language::Ja);
    assert_eq!(cfg.debounce_ms, 250);
    assert_eq!(cfg.font_pt, 12);
    assert_eq!(cfg.hotkey, "ctrl+space");
}

#[test]
fn config_parse_garbage_returns_defaults() {
    let ini = "\
not_an_ini_line
source=fr
target=xx
debounce_ms=abc
font_pt=999
hotkey=ctrl+xx
=empty_key
";
    let cfg = AppConfig::parse(ini);
    assert_eq!(cfg, AppConfig::default());
}

#[test]
fn config_roundtrip() {
    let orig = AppConfig {
        source: Language::Ko,
        target: Language::En,
        my_lang: Language::En,
        partner_lang: Language::Ko,
        read_source: None,
        debounce_ms: 180,
        font_pt: 15,
        bar_font_pt: 14,
        hotkey: "ctrl+alt+t".to_string(),
        global_hotkey: "ctrl+alt+q".to_string(),
        auto_on_select: true,
        always_on_top: false,
        fallback_enabled: false,
        last_file: Some(PathBuf::from(r"C:\notes\doc.txt")),
    };
    let text = orig.serialize();
    let parsed = AppConfig::parse(&text);
    assert_eq!(parsed, orig);
}

#[test]
fn hotkey_parse_ctrl_space() {
    assert_eq!(parse_hotkey("ctrl+space"), Some((0x0002, 0x20)));
    assert_eq!(parse_hotkey(" Ctrl + Space "), Some((0x0002, 0x20)));
}

#[test]
fn hotkey_parse_ctrl_alt_t() {
    assert_eq!(parse_hotkey("ctrl+alt+t"), Some((0x0003, b'T' as u32)));
    assert_eq!(parse_hotkey("CTRL+ALT+T"), Some((0x0003, b'T' as u32)));
}

#[test]
fn hotkey_parse_invalid_returns_none() {
    assert_eq!(parse_hotkey(""), None);
    assert_eq!(parse_hotkey("ctrl+"), None);
    assert_eq!(parse_hotkey("space"), None);
    assert_eq!(parse_hotkey("ctrl+alt+xx"), None);
    assert_eq!(parse_hotkey("gibberish"), None);
}

#[test]
fn hotkey_general_ctrl_alt_space() {
    assert_eq!(parse_hotkey("ctrl+alt+space"), Some((0x0003, 0x20)));
    assert_eq!(normalize_hotkey(" Alt + Ctrl + Space "), "ctrl+alt+space");
}

#[test]
fn hotkey_general_ctrl_shift_k_and_normalize() {
    assert_eq!(parse_hotkey("ctrl+shift+k"), Some((0x0006, b'K' as u32)));
    assert_eq!(normalize_hotkey(" Shift + CTRL + K "), "ctrl+shift+k");
    assert_eq!(parse_hotkey("win+f12"), Some((0x0008, 0x7B)));
    assert_eq!(parse_hotkey("alt+9"), Some((0x0001, b'9' as u32)));
}

#[test]
fn hotkey_general_no_modifier_returns_none() {
    assert_eq!(parse_hotkey("space"), None);
    assert_eq!(parse_hotkey("k"), None);
    assert_eq!(normalize_hotkey("space"), "");
}

#[test]
fn hotkey_general_invalid_key_returns_none() {
    assert_eq!(parse_hotkey("ctrl+alt+xx"), None);
    assert_eq!(parse_hotkey("ctrl+f0"), None);
    assert_eq!(parse_hotkey("ctrl+f13"), None);
    assert_eq!(parse_hotkey("ctrl+ctrl+a"), None);
}

#[test]
fn config_last_file_and_corrupt_warnings() {
    let ini = "\
not_an_ini_line
source=xx
last_file = C:\\tmp\\sample.txt
";
    let (cfg, warnings) = AppConfig::parse_with_warnings(ini);
    assert_eq!(cfg.source, Language::Vi);
    assert_eq!(cfg.last_file, Some(PathBuf::from(r"C:\tmp\sample.txt")));
    assert_eq!(warnings.len(), 2);
}

#[test]
fn hotkey_parse_global_and_quit() {
    assert_eq!(parse_hotkey("ctrl+alt+space"), Some((0x0003, 0x20)));
    assert_eq!(
        parse_hotkey(" Ctrl + Alt + Q "),
        Some((0x0003, b'Q' as u32))
    );
}

#[test]
fn config_global_hotkey_default_and_invalid() {
    assert_eq!(AppConfig::default().global_hotkey, "ctrl+alt+space");
    let (cfg, warnings) = AppConfig::parse_with_warnings("global_hotkey=ctrl+alt+q\n");
    assert_eq!(cfg.global_hotkey, "ctrl+alt+q");
    assert!(warnings.is_empty());

    let (bad, bad_warnings) = AppConfig::parse_with_warnings("global_hotkey=ctrl+alt+xx\n");
    assert_eq!(bad.global_hotkey, "ctrl+alt+space");
    assert_eq!(bad_warnings.len(), 1);
}

#[test]
fn config_ignores_legacy_auto_keys_silently() {
    let ini = "auto_reply_on_select=maybe\nreply_hotkey=ctrl+alt+shift+space\npartner_lang=ja\n";
    let (cfg, warnings) = AppConfig::parse_with_warnings(ini);
    assert!(warnings.is_empty());
    assert_eq!(cfg.partner_lang, Language::Ja);
    let serialized = cfg.serialize();
    assert!(!serialized.contains("auto_reply_on_select"));
    assert!(!serialized.contains("reply_hotkey"));
}

#[test]
fn config_migration_my_and_partner_lang() {
    let old_both = AppConfig::parse("source=en\ntarget=vi\n");
    assert_eq!(old_both.my_lang, Language::Vi);
    assert_eq!(old_both.partner_lang, Language::En);

    let old_target_only = AppConfig::parse("target=ja\n");
    assert_eq!(old_target_only.my_lang, Language::Ja);
    assert_eq!(old_target_only.partner_lang, Language::Zh);
}

#[test]
fn config_phase7a3_roundtrip_and_save_partner() {
    let dir = std::env::temp_dir().join(format!("tw_cfg_partner_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.ini");

    let cfg = AppConfig {
        my_lang: Language::En,
        partner_lang: Language::Ja,
        last_file: Some(PathBuf::from(r"C:\keep.txt")),
        ..AppConfig::default()
    };
    let parsed = AppConfig::parse(&cfg.serialize());
    assert_eq!(parsed, cfg);

    std::fs::write(&path, cfg.serialize()).unwrap();
    save_partner_lang(&path, Language::Ko).unwrap();
    let reloaded = AppConfig::parse(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(reloaded.partner_lang, Language::Ko);
    assert_eq!(reloaded.my_lang, Language::En);
    assert_eq!(reloaded.last_file, Some(PathBuf::from(r"C:\keep.txt")));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_read_source_roundtrip_auto_and_ja() {
    assert_eq!(AppConfig::default().read_source, None);

    let (auto_cfg, auto_w) = AppConfig::parse_with_warnings("read_source=auto\n");
    assert_eq!(auto_cfg.read_source, None);
    assert!(auto_w.is_empty());
    assert!(auto_cfg.serialize().contains("read_source=auto\n"));

    let (ja_cfg, ja_w) = AppConfig::parse_with_warnings("read_source=ja\n");
    assert_eq!(ja_cfg.read_source, Some(Language::Ja));
    assert!(ja_w.is_empty());
    let serialized = ja_cfg.serialize();
    assert!(serialized.contains("read_source=ja\n"));
    assert_eq!(
        AppConfig::parse(&serialized).read_source,
        Some(Language::Ja)
    );

    let (bad_cfg, bad_w) = AppConfig::parse_with_warnings("read_source=xx\n");
    assert_eq!(bad_cfg.read_source, None);
    assert_eq!(bad_w.len(), 1);
}

#[test]
fn config_save_global_settings_preserves_editor_keys() {
    let dir = std::env::temp_dir().join(format!("tw_cfg_global_8g_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.ini");
    std::fs::write(
        &path,
        "source=en\ntarget=ko\ndebounce_ms=320\nfont_pt=14\nbar_font_pt=15\nhotkey=ctrl+alt+t\nglobal_hotkey=ctrl+shift+d\nlast_file=C:\\keep.txt\n",
    )
    .unwrap();

    save_global_settings(
        &path,
        Language::Vi,
        Language::Ja,
        Some(Language::En),
        false,
        true,
        false,
        15,
    )
    .unwrap();
    let reloaded = AppConfig::parse(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(reloaded.my_lang, Language::Vi);
    assert_eq!(reloaded.partner_lang, Language::Ja);
    assert_eq!(reloaded.read_source, Some(Language::En));
    assert!(!reloaded.auto_on_select);
    assert!(reloaded.always_on_top);
    assert_eq!(reloaded.global_hotkey, "ctrl+shift+d");
    assert_eq!(reloaded.source, Language::En);
    assert_eq!(reloaded.target, Language::Ko);
    assert_eq!(reloaded.debounce_ms, 320);
    assert_eq!(reloaded.font_pt, 14);
    assert_eq!(reloaded.bar_font_pt, 15);
    assert_eq!(reloaded.hotkey, "ctrl+alt+t");
    assert_eq!(reloaded.last_file, Some(PathBuf::from(r"C:\keep.txt")));
    assert!(!dir.join("config.ini.tmp").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_stamp_changed_checks_mtime_and_len() {
    let base = ConfigStamp {
        modified: Some(UNIX_EPOCH + Duration::from_secs(10)),
        len: 100,
    };
    let same = ConfigStamp {
        modified: Some(UNIX_EPOCH + Duration::from_secs(10)),
        len: 100,
    };
    let diff_time = ConfigStamp {
        modified: Some(UNIX_EPOCH + Duration::from_secs(11)),
        len: 100,
    };
    let diff_len = ConfigStamp {
        modified: Some(UNIX_EPOCH + Duration::from_secs(10)),
        len: 101,
    };
    assert!(!base.changed(same));
    assert!(base.changed(diff_time));
    assert!(base.changed(diff_len));
}

#[test]
fn config_parse_strict_accepts_valid_and_rejects_garbage() {
    let ok = parse_strict("partner_lang=ja\n").unwrap();
    assert_eq!(ok.partner_lang, Language::Ja);
    assert!(parse_strict("not valid ini\n").is_err());
    assert!(parse_strict("  \n").is_err());
    assert!(parse_strict("my_lang=vi\npartner_lang=vi\n").is_err());
}

#[test]
fn config_always_on_top_default_is_false() {
    assert!(!AppConfig::default().always_on_top);
    let (cfg, warnings) = AppConfig::parse_with_warnings("always_on_top=maybe\n");
    assert!(!cfg.always_on_top);
    assert_eq!(warnings.len(), 1);
}

#[test]
fn config_always_on_top_roundtrip_true() {
    let (cfg, warnings) = AppConfig::parse_with_warnings("always_on_top=true\n");
    assert!(cfg.always_on_top);
    assert!(warnings.is_empty());

    let serialized = cfg.serialize();
    assert!(serialized.contains("always_on_top=true\n"));
    assert!(AppConfig::parse(&serialized).always_on_top);
}

#[test]
fn config_auto_on_select_default_true_and_roundtrip() {
    assert!(AppConfig::default().auto_on_select);
    let (cfg, warnings) = AppConfig::parse_with_warnings("auto_on_select=false\n");
    assert!(!cfg.auto_on_select);
    assert!(warnings.is_empty());

    let serialized = cfg.serialize();
    assert!(serialized.contains("auto_on_select=false\n"));
    assert!(!AppConfig::parse(&serialized).auto_on_select);
}

#[test]
fn config_fallback_enabled_default_false_and_roundtrip() {
    assert!(!AppConfig::default().fallback_enabled);
    let (cfg, warnings) = AppConfig::parse_with_warnings("fallback_enabled=true\n");
    assert!(cfg.fallback_enabled);
    assert!(warnings.is_empty());

    let serialized = cfg.serialize();
    assert!(serialized.contains("fallback_enabled=true\n"));
    assert!(AppConfig::parse(&serialized).fallback_enabled);

    let (bad, bad_warnings) = AppConfig::parse_with_warnings("fallback_enabled=maybe\n");
    assert!(!bad.fallback_enabled);
    assert_eq!(bad_warnings.len(), 1);
}

#[test]
fn config_save_global_settings_roundtrips_fallback_and_bar_font_and_rejects_out_of_range() {
    let dir = std::env::temp_dir().join(format!("tw_cfg_10a_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.ini");
    std::fs::write(&path, "source=en\ntarget=ko\nlast_file=C:\\keep.txt\n").unwrap();

    save_global_settings(
        &path,
        Language::Vi,
        Language::En,
        None,
        true,
        true,
        true,
        16,
    )
    .unwrap();
    let reloaded = AppConfig::parse(&std::fs::read_to_string(&path).unwrap());
    assert!(reloaded.fallback_enabled);
    assert_eq!(reloaded.bar_font_pt, 16);
    assert_eq!(reloaded.source, Language::En);
    assert_eq!(reloaded.target, Language::Ko);
    assert_eq!(reloaded.last_file, Some(PathBuf::from(r"C:\keep.txt")));

    let (low, w_low) = AppConfig::parse_with_warnings("bar_font_pt=7\n");
    assert_eq!(low.bar_font_pt, 12);
    assert_eq!(w_low.len(), 1);

    let (high, w_high) = AppConfig::parse_with_warnings("bar_font_pt=17\n");
    assert_eq!(high.bar_font_pt, 12);
    assert_eq!(w_high.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}
