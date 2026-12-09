use std::time::{Duration, Instant};

use tw_core::{detect_language, Language};
use tw_global::flow::{
    choose_auto_intent, choose_intent, clamp_anchor, is_same_text, resolve_action_is_replace,
    should_restore_after, Intent,
};
use tw_global::hook::{action_for_key, decode_key_event, encode_action, KeyAction};
use tw_global::mouse::{decide_mouse_up, is_drag, resolve_hotkey_anchor, MouseUpAction};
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
    };
    assert!(validate_settings(&invalid).is_err());

    let valid = SettingsSnapshot {
        my_lang: Language::Vi,
        partner_lang: Language::Ja,
        read_source: None,
        auto_on_select: true,
        always_on_top: true,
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
    };
    assert!(validate_settings(&snap).is_err());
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
