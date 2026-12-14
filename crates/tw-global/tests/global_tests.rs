use std::time::{Duration, Instant};

use tw_core::{detect_language, Language};
use tw_global::about::{about_lines, explorer_command};
use tw_global::autostart::autostart_command;
use tw_global::flow::{
    choose_auto_intent, choose_intent, clamp_anchor, is_same_text, resolve_action_is_replace,
    should_restore_after, Intent,
};
use tw_global::hook::{action_for_key, decode_key_event, encode_action, KeyAction};
use tw_global::mouse::{decide_mouse_up, is_drag, resolve_hotkey_anchor, MouseUpAction};
use tw_global::rate_gate::RateGate;
use tw_global::selection::{prepare_text, SelectError, MAX_SELECTION_CHARS};
use tw_global::settings::{format_preview, validate_settings, SettingsSnapshot};
use tw_ui_win::Rect;

#[test]
fn action_for_key_enter_shift_enter_esc() {
    assert_eq!(action_for_key(0x0D, false), Some(KeyAction::Copy));
    assert_eq!(action_for_key(0x0D, true), Some(KeyAction::Replace));
    assert_eq!(action_for_key(0x1B, false), Some(KeyAction::Cancel));
    assert_eq!(action_for_key(0x1B, true), Some(KeyAction::Cancel));
    assert_eq!(action_for_key(b'A' as u32, false), None);
}

#[test]
fn action_for_key_digits_one_to_nine() {
    assert_eq!(action_for_key(0x31, false), Some(KeyAction::CopyN(0)));
    assert_eq!(action_for_key(0x35, true), Some(KeyAction::CopyN(4)));
    assert_eq!(action_for_key(0x39, false), Some(KeyAction::CopyN(8)));
    assert_eq!(action_for_key(0x30, false), None);
}

#[test]
fn selection_prepare_text_trims_and_rejects_empty() {
    assert_eq!(
        prepare_text("  Hello world  "),
        Ok("Hello world".to_string())
    );
    assert_eq!(prepare_text(""), Err(SelectError::NoSelection));
    assert_eq!(prepare_text("   \r\n\t  "), Err(SelectError::NoSelection));
}

#[test]
fn selection_prepare_text_caps_at_400_chars() {
    let at_limit: String = "a".repeat(MAX_SELECTION_CHARS);
    assert_eq!(prepare_text(&at_limit).map(|s| s.chars().count()), Ok(400));

    let over_limit: String = "a".repeat(MAX_SELECTION_CHARS + 1);
    assert_eq!(prepare_text(&over_limit), Err(SelectError::TooLong));
}

#[test]
fn should_restore_after_copy_and_replace() {
    assert!(!should_restore_after(KeyAction::Copy));
    assert!(!should_restore_after(KeyAction::CopyN(2)));
    assert!(!should_restore_after(KeyAction::Cancel));
    assert!(should_restore_after(KeyAction::Replace));
}

#[test]
fn action_for_key_tab_and_shift_tab() {
    assert_eq!(action_for_key(0x09, false), Some(KeyAction::Copy));
    assert_eq!(action_for_key(0x09, true), Some(KeyAction::Replace));
}

#[test]
fn intent_read_and_reply_default_actions() {
    assert!(!resolve_action_is_replace(Intent::Read, KeyAction::Copy));
    assert!(resolve_action_is_replace(Intent::Read, KeyAction::Replace));
    assert!(resolve_action_is_replace(Intent::Reply, KeyAction::Copy));
    assert!(!resolve_action_is_replace(
        Intent::Reply,
        KeyAction::Replace
    ));
    assert!(!resolve_action_is_replace(
        Intent::Reply,
        KeyAction::CopyN(1)
    ));
}

#[test]
fn clamp_anchor_keeps_within_work_area() {
    let work = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    assert_eq!(clamp_anchor((300, 200), work), (300, 200));
    assert_eq!(clamp_anchor((-50, 2000), work), (0, 1039));
}

#[test]
fn settings_rejects_same_my_and_partner_lang() {
    let invalid = SettingsSnapshot {
        my_lang: Language::Vi,
        partner_lang: Language::Vi,
        read_source: None,
        auto_on_select: true,
        always_on_top: false,
        autostart: false,
        fallback_enabled: false,
        bar_font_pt: 12,
    };
    assert!(validate_settings(&invalid).is_err());

    let valid = SettingsSnapshot {
        my_lang: Language::Vi,
        partner_lang: Language::Ja,
        read_source: None,
        auto_on_select: true,
        always_on_top: true,
        autostart: true,
        fallback_enabled: true,
        bar_font_pt: 14,
    };
    assert!(validate_settings(&valid).is_ok());

    let (read, reply) = format_preview(valid.my_lang, valid.partner_lang, valid.read_source);
    assert_eq!(read, "Đọc: Tự nhận → Tiếng Việt");
    assert_eq!(reply, "Trả lời: Tiếng Việt → Tiếng Nhật");
}

#[test]
fn equal_languages_rejected() {
    let snap = SettingsSnapshot {
        my_lang: Language::Ko,
        partner_lang: Language::Ko,
        read_source: None,
        auto_on_select: false,
        always_on_top: false,
        autostart: false,
        fallback_enabled: false,
        bar_font_pt: 12,
    };
    assert!(validate_settings(&snap).is_err());
}

#[test]
fn autostart_command_wraps_path_with_spaces_in_quotes() {
    assert_eq!(
        autostart_command(r"C:\Program Files\Translator Writer\TranslatorWriter.exe"),
        r#""C:\Program Files\Translator Writer\TranslatorWriter.exe""#
    );
    assert_eq!(
        autostart_command(r#"  "C:\My App\TranslatorWriter.exe"  "#),
        r#""C:\My App\TranslatorWriter.exe""#
    );
}

#[test]
fn settings_rejects_bar_font_pt_out_of_range() {
    let mut snap = SettingsSnapshot {
        my_lang: Language::Vi,
        partner_lang: Language::En,
        read_source: None,
        auto_on_select: true,
        always_on_top: false,
        autostart: false,
        fallback_enabled: false,
        bar_font_pt: 7,
    };
    assert!(validate_settings(&snap).is_err());
    snap.bar_font_pt = 17;
    assert!(validate_settings(&snap).is_err());
    snap.bar_font_pt = 8;
    assert!(validate_settings(&snap).is_ok());
    snap.bar_font_pt = 16;
    assert!(validate_settings(&snap).is_ok());
}

#[test]
fn choose_intent_vietnamese_replies_and_other_reads() {
    assert_eq!(
        choose_intent(detect_language("Xin chào bạn"), Language::Vi, None),
        Intent::Reply
    );
    assert_eq!(
        choose_intent(detect_language("khong biet"), Language::Vi, None),
        Intent::Reply
    );
    assert_eq!(
        choose_intent(detect_language("Hello world"), Language::Vi, None),
        Intent::Read
    );
    assert_eq!(
        choose_intent(detect_language("你好"), Language::Vi, None),
        Intent::Read
    );
    assert_eq!(
        choose_intent(detect_language("12345"), Language::Vi, None),
        Intent::Read
    );
}

#[test]
fn choose_intent_forced_overrides_detected() {
    assert_eq!(
        choose_intent(Some(Language::Vi), Language::Vi, Some(Intent::Read)),
        Intent::Read
    );
    assert_eq!(
        choose_intent(Some(Language::En), Language::Vi, Some(Intent::Reply)),
        Intent::Reply
    );
}

#[test]
fn encode_decode_replace_n_and_reply_replace() {
    let (w, l) = encode_action(KeyAction::ReplaceN(2));
    assert_eq!(
        decode_key_event(w, l),
        Some((KeyAction::ReplaceN(2), "replace"))
    );
    assert!(should_restore_after(KeyAction::ReplaceN(0)));
    assert!(resolve_action_is_replace(
        Intent::Reply,
        KeyAction::ReplaceN(0)
    ));
    assert!(!resolve_action_is_replace(
        Intent::Read,
        KeyAction::ReplaceN(0)
    ));
}

#[test]
fn is_same_text_normalizes_trim_and_case() {
    assert!(is_same_text("  Hello World  ", "hello world"));
    assert!(!is_same_text("khong biet", "don't know"));
}

#[test]
fn drag_below_threshold_ignored() {
    assert!(!is_drag((100, 100), (107, 100)));
    assert!(!is_drag((100, 100), (100, 107)));
    assert!(!is_drag((100, 100), (105, 105)));
    assert!(is_drag((100, 100), (108, 100)));
    assert!(is_drag((100, 100), (100, 92)));
}

#[test]
fn anchor_uses_recent_mouse_up() {
    let now = Instant::now();
    let recent = now.checked_sub(Duration::from_millis(1_500)).unwrap_or(now);
    let recent_up = Some((320, 240, recent));
    assert_eq!(resolve_hotkey_anchor(recent_up, now, (10, 20)), (320, 240));

    let stale_up = Some((320, 240, now));
    let later = now + Duration::from_millis(3_500);
    assert_eq!(resolve_hotkey_anchor(stale_up, later, (10, 20)), (10, 20));
    assert_eq!(resolve_hotkey_anchor(None, now, (10, 20)), (10, 20));
}

#[test]
fn auto_skips_my_lang_and_reads_other() {
    assert_eq!(
        choose_auto_intent(detect_language("Xin chào bạn"), Language::Vi),
        None
    );
    assert_eq!(
        choose_auto_intent(detect_language("khong biet"), Language::Vi),
        None
    );
    assert_eq!(
        choose_auto_intent(detect_language("Hello world"), Language::Vi),
        Some(Intent::Read)
    );
    assert_eq!(choose_auto_intent(None, Language::Vi), Some(Intent::Read));
}

#[test]
fn auto_off_ignored() {
    assert_eq!(
        decide_mouse_up(false, true, false, false),
        MouseUpAction::Ignore
    );
    assert_eq!(
        decide_mouse_up(false, true, true, false),
        MouseUpAction::Ignore
    );
}

#[test]
fn short_drag_ignored() {
    assert_eq!(
        decide_mouse_up(true, false, false, false),
        MouseUpAction::Ignore
    );
    assert_eq!(
        decide_mouse_up(true, false, true, false),
        MouseUpAction::Ignore
    );
}

#[test]
fn bar_open_dismiss_then_start() {
    assert_eq!(
        decide_mouse_up(true, true, true, false),
        MouseUpAction::DismissThenStart
    );
    assert_eq!(
        decide_mouse_up(true, true, false, false),
        MouseUpAction::Start
    );
}

#[test]
fn cooldown_ignored() {
    assert_eq!(
        decide_mouse_up(true, true, false, true),
        MouseUpAction::Ignore
    );
    assert_eq!(
        decide_mouse_up(true, true, true, true),
        MouseUpAction::Ignore
    );
}

#[test]
fn rate_gate_default_wait_is_60s() {
    let t0 = Instant::now();
    let mut gate = RateGate::new();
    assert!(!gate.blocked(t0));
    assert_eq!(gate.remaining_secs(t0), 0);

    assert_eq!(gate.on_rate_limited(t0, None), 60);
    assert!(gate.blocked(t0));
    assert_eq!(gate.remaining_secs(t0), 60);
    assert!(gate.blocked(t0 + Duration::from_secs(59)));
    assert!(!gate.blocked(t0 + Duration::from_secs(60)));
    assert_eq!(gate.remaining_secs(t0 + Duration::from_secs(60)), 0);

    gate.on_success();
    assert!(!gate.blocked(t0));
    assert_eq!(gate.on_rate_limited(t0, None), 60);
}

#[test]
fn rate_gate_clamps_retry_after_10_to_300() {
    let t0 = Instant::now();
    let mut low = RateGate::new();
    assert_eq!(low.on_rate_limited(t0, Some(2)), 10);

    let mut high = RateGate::new();
    assert_eq!(high.on_rate_limited(t0, Some(999)), 300);
}

#[test]
fn rate_gate_strikes_double_120_240_and_cap_300() {
    let t0 = Instant::now();
    let mut gate = RateGate::new();
    assert_eq!(gate.on_rate_limited(t0, None), 60);
    assert_eq!(
        gate.on_rate_limited(t0 + Duration::from_secs(60), None),
        120
    );
    assert_eq!(
        gate.on_rate_limited(t0 + Duration::from_secs(180), None),
        240
    );
    assert_eq!(
        gate.on_rate_limited(t0 + Duration::from_secs(420), Some(100)),
        300
    );
}

#[test]
fn rate_gate_remaining_decreases_over_time() {
    let t0 = Instant::now();
    let mut gate = RateGate::new();
    gate.on_rate_limited(t0, Some(60));
    assert_eq!(gate.remaining_secs(t0 + Duration::from_secs(15)), 45);
    assert_eq!(gate.remaining_secs(t0 + Duration::from_millis(15_200)), 45);
    assert_eq!(gate.remaining_secs(t0 + Duration::from_secs(59)), 1);
    assert_eq!(gate.remaining_secs(t0 + Duration::from_secs(60)), 0);
}

#[test]
fn about_lines_contains_version_and_author() {
    let joined = about_lines().join("\n");
    assert!(joined.contains(env!("CARGO_PKG_VERSION")));
    assert!(joined.contains("SHIKOGORU"));
}

#[test]
fn explorer_command_wraps_path_with_spaces_in_quotes() {
    assert_eq!(
        explorer_command(r"C:\Users\Test User\AppData\Roaming\TranslatorWriter"),
        r#"explorer.exe "C:\Users\Test User\AppData\Roaming\TranslatorWriter""#
    );
}
