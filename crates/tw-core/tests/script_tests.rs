use tw_core::{
    cjk_context, detect_language, runs_of, script_of, CjkContext, Language, Run, ScriptClass,
};

#[test]
fn script_of_classifies_four_scripts_and_common() {
    assert_eq!(script_of('A'), ScriptClass::Latin);
    assert_eq!(script_of('ệ'), ScriptClass::Latin);
    assert_eq!(script_of('汉'), ScriptClass::Han);
    assert_eq!(script_of('あ'), ScriptClass::Kana);
    assert_eq!(script_of('カ'), ScriptClass::Kana);
    assert_eq!(script_of('한'), ScriptClass::Hangul);
    assert_eq!(script_of(' '), ScriptClass::Common);
    assert_eq!(script_of('5'), ScriptClass::Common);
    assert_eq!(script_of('。'), ScriptClass::Common);
}

#[test]
fn runs_of_merges_common_without_splitting() {
    let text = "Tôi viết 我 123 好。";
    let runs = runs_of(text);
    let han_start = text.find('我').unwrap();
    assert_eq!(
        runs,
        vec![
            Run {
                start: 0,
                end: han_start,
                class: ScriptClass::Latin,
            },
            Run {
                start: han_start,
                end: text.len(),
                class: ScriptClass::Han,
            },
        ]
    );
}

#[test]
fn runs_of_leading_common_defaults_to_latin() {
    let text = "123 你好";
    let runs = runs_of(text);
    let han_start = text.find('你').unwrap();
    assert_eq!(
        runs,
        vec![
            Run {
                start: 0,
                end: han_start,
                class: ScriptClass::Latin,
            },
            Run {
                start: han_start,
                end: text.len(),
                class: ScriptClass::Han,
            },
        ]
    );
}

#[test]
fn cjk_context_detects_ja_and_ko() {
    assert_eq!(cjk_context("日本語のテスト"), CjkContext::Ja);
    assert_eq!(cjk_context("한국어 漢字"), CjkContext::Ko);
}

#[test]
fn cjk_context_defaults_to_zh_for_han_and_vietnamese() {
    assert_eq!(cjk_context("我喜欢中文"), CjkContext::Zh);
    assert_eq!(cjk_context("Tôi viết tiếng Việt"), CjkContext::Zh);
    assert_eq!(cjk_context("Trích dẫn 你好 trong câu Việt"), CjkContext::Zh);
}

#[test]
fn detect_language_zh() {
    assert_eq!(detect_language("你好世界"), Some(Language::Zh));
}

#[test]
fn detect_language_ja() {
    assert_eq!(detect_language("こんにちは世界"), Some(Language::Ja));
}

#[test]
fn detect_language_ko() {
    assert_eq!(detect_language("안녕하세요 世界"), Some(Language::Ko));
}

#[test]
fn detect_language_vi() {
    assert_eq!(detect_language("Xin chào thế giới"), Some(Language::Vi));
}

#[test]
fn detect_language_en_and_none() {
    assert_eq!(detect_language("Hello world!"), Some(Language::En));
    assert_eq!(detect_language("12345 !@#"), None);
}

#[test]
fn detect_language_unaccented_vi() {
    assert_eq!(detect_language("khong biet"), Some(Language::Vi));
}

#[test]
fn detect_language_english_not_vi() {
    assert_eq!(detect_language("hello world"), Some(Language::En));
}
