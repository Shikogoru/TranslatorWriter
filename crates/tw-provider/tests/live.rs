#![cfg(feature = "live")]

use std::time::Instant;

use tw_core::{Epoch, Language, LanguagePair, TranslationRequest, Translator};
use tw_provider::{BingTranslator, GoogleTranslator};

#[test]
fn live_translate_xin_chao() {
    let translator = GoogleTranslator::new().expect("create GoogleTranslator");
    let req = TranslationRequest {
        epoch: Epoch(1),
        text: "Xin chào".to_string(),
        pair: LanguagePair::new(Language::Vi, Language::Zh),
        detect_source: false,
    };
    let set = translator.translate(&req).expect("live Google translate");
    assert!((1..=6).contains(&set.items.len()));
    assert!(!set.items[0].text.is_empty());
}

#[test]
fn bing_live() {
    let translator = BingTranslator::new().expect("create BingTranslator");
    let req = TranslationRequest {
        epoch: Epoch(1),
        text: "xin chào".to_string(),
        pair: LanguagePair::new(Language::Vi, Language::En),
        detect_source: false,
    };
    let t0 = Instant::now();
    let res = translator.translate(&req);
    let ms = t0.elapsed().as_millis();
    match &res {
        Ok(set) => {
            let first = set.items.first().map(|c| c.text.as_str()).unwrap_or("");
            println!("bing_live ok text=\"{first}\" ms={ms}");
        }
        Err(err) => {
            println!("bing_live err={err:?} ms={ms}");
        }
    }
    let set = res.expect("bing_live translate");
    assert!(!set.items[0].text.is_empty());
}
