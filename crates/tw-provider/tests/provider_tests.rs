use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tw_core::{
    Candidate, CandidateSet, Epoch, Language, LanguagePair, Origin, TranslateError,
    TranslationRequest, Translator,
};
use tw_provider::bing::{
    bing_lang_code, build_bing_body, build_bing_url, parse_bing_response, BING_TRANSLATE_URL,
};
use tw_provider::error::HttpError;
use tw_provider::fallback::{should_fallback, CircuitBreaker, FallbackTranslator};
use tw_provider::google::{build_query, build_url, parse_response, parse_response_with_headers};
use tw_provider::headers::request_headers;
use tw_provider::json::{self, escape_json_string, JsonError, Value, MAX_DEPTH};
use tw_provider::throttle::delay_for;
use tw_provider::urlenc::percent_encode;
use tw_provider::winhttp::{parse_https_url, parse_proxy};
use tw_provider::{CachedTranslator, Worker};

const FIXTURE_BING_OK: &[u8] = include_bytes!("../fixtures/bing_ok.json");
const FIXTURE_BING_ERR: &[u8] = include_bytes!("../fixtures/bing_err.json");
const FIXTURE_BING_DETECT: &[u8] = include_bytes!("../fixtures/bing_detect.json");

const FIXTURE_SINGLE: &[u8] = include_bytes!("../fixtures/single.json");
const FIXTURE_WORD: &[u8] = include_bytes!("../fixtures/word.json");
const FIXTURE_SYNTHETIC_DICT: &[u8] = include_bytes!("../fixtures/synthetic_dict.json");
const FIXTURE_BAD: &[u8] = include_bytes!("../fixtures/bad.json");
const FIXTURE_429: &str = include_str!("../fixtures/429.txt");

fn make_req(epoch: u64, text: &str) -> TranslationRequest {
    TranslationRequest {
        epoch: Epoch(epoch),
        text: text.to_string(),
        pair: LanguagePair::new(Language::Vi, Language::Zh),
        detect_source: false,
    }
}

#[test]
fn urlenc_ascii_and_unreserved() {
    assert_eq!(percent_encode("AZaz09-_.~"), "AZaz09-_.~");
}

#[test]
fn urlenc_vietnamese_and_space_as_pct20() {
    assert_eq!(percent_encode("Xin chào"), "Xin%20ch%C3%A0o");
    assert_eq!(percent_encode("tiếng Việt"), "ti%E1%BA%BFng%20Vi%E1%BB%87t");
}

#[test]
fn urlenc_reserved_delimiters() {
    assert_eq!(percent_encode("a&b?c=d/e+f"), "a%26b%3Fc%3Dd%2Fe%2Bf");
}

#[test]
fn json_parses_real_fixtures() {
    let single = std::str::from_utf8(FIXTURE_SINGLE).unwrap();
    let val = json::parse(single).unwrap();
    assert!(matches!(val, Value::Array(ref items) if items.len() == 8));

    let word = std::str::from_utf8(FIXTURE_WORD).unwrap();
    let val_word = json::parse(word).unwrap();
    assert!(matches!(val_word, Value::Array(ref items) if items.len() == 8));
}

#[test]
fn json_parses_escapes_and_surrogate_pair() {
    let raw = r#"["\"\\\/\b\f\n\r\t","\u0041\uD83D\uDE00"]"#;
    let val = json::parse(raw).unwrap();
    assert_eq!(
        val,
        Value::Array(vec![
            Value::String("\"\\/\u{0008}\u{000C}\n\r\t".to_string()),
            Value::String("A😀".to_string()),
        ])
    );
}

#[test]
fn json_parses_numbers_signed_and_exponent() {
    let raw = r#"[-0, 42, -3.25, 1e3, -2.5E-2, {"ok": true, "no": false, "n": null}]"#;
    let val = json::parse(raw).unwrap();
    let Value::Array(items) = val else {
        panic!("expected array");
    };
    assert_eq!(items[0], Value::Number(0.0));
    assert_eq!(items[1], Value::Number(42.0));
    assert_eq!(items[2], Value::Number(-3.25));
    assert_eq!(items[3], Value::Number(1000.0));
    assert_eq!(items[4], Value::Number(-0.025));
}

#[test]
fn json_rejects_empty_and_malformed() {
    assert_eq!(json::parse(""), Err(JsonError::UnexpectedEof));
    assert!(json::parse("[1, 2").is_err());
    assert!(json::parse("[1, 2,]").is_err());
    assert!(json::parse(r#"{"a":1,}"#).is_err());
    assert!(json::parse(r#"{"a":1} extra"#).is_err());
    assert!(json::parse(r#""\uD800""#).is_err());
}

#[test]
fn json_rejects_depth_over_64() {
    let ok_depth = format!("{}0{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(json::parse(&ok_depth).is_ok());

    let too_deep = format!(
        "{}0{}",
        "[".repeat(MAX_DEPTH + 1),
        "]".repeat(MAX_DEPTH + 1)
    );
    assert_eq!(json::parse(&too_deep), Err(JsonError::MaxDepthExceeded));
}

#[test]
fn google_build_url_encodes_query_and_codes() {
    let pair = LanguagePair::new(Language::Vi, Language::Zh);
    let url = build_url(pair, "Xin chào");
    assert_eq!(
        url,
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=vi&tl=zh-CN&dt=t&dt=bd&q=Xin%20ch%C3%A0o"
    );
}

#[test]
fn google_build_query_auto_and_explicit() {
    let pair = LanguagePair::new(Language::Vi, Language::Zh);
    let q_auto = build_query(pair, "hello", true);
    assert!(q_auto.contains("sl=auto&tl=zh-CN"));

    let q_fixed = build_query(pair, "hello", false);
    assert!(q_fixed.contains("sl=vi&tl=zh-CN"));
}

#[test]
fn google_parse_single_fixture() {
    let set = parse_response(200, FIXTURE_SINGLE).unwrap();
    assert_eq!(
        set.items,
        vec![Candidate {
            text: "你好".to_string(),
            origin: Origin::Primary,
        }]
    );
}

#[test]
fn google_parse_word_fixture() {
    let set = parse_response(200, FIXTURE_WORD).unwrap();
    assert_eq!(
        set.items,
        vec![Candidate {
            text: "好的".to_string(),
            origin: Origin::Primary,
        }]
    );
}

#[test]
fn google_parse_synthetic_dict_dedupes_and_caps_at_6() {
    let set = parse_response(200, FIXTURE_SYNTHETIC_DICT).unwrap();
    assert_eq!(set.items.len(), 6);
    assert_eq!(set.items[0].text, "你好");
    assert_eq!(set.items[0].origin, Origin::Primary);
    assert_eq!(set.items[1].text, "您好");
    assert_eq!(set.items[1].origin, Origin::Dictionary);
    assert!(set
        .items
        .iter()
        .all(|c| c.origin != Origin::Primary || c.text == "你好"));
}

#[test]
fn google_parse_bad_html_and_empty_array() {
    assert_eq!(
        parse_response(200, FIXTURE_BAD),
        Err(TranslateError::BadResponse)
    );
    assert_eq!(
        parse_response(200, br#"[[],null,"vi"]"#),
        Err(TranslateError::BadResponse)
    );
}

#[test]
fn google_parse_status_429_and_quota() {
    let (headers_429, body_429) = FIXTURE_429.split_once("\n\n").unwrap();
    assert_eq!(
        parse_response_with_headers(429, headers_429, body_429.as_bytes()),
        Err(TranslateError::RateLimited {
            retry_after_secs: Some(30),
        })
    );
    assert_eq!(
        parse_response(429, b"limit"),
        Err(TranslateError::RateLimited {
            retry_after_secs: None,
        })
    );
    assert_eq!(parse_response(403, b"{}"), Err(TranslateError::Quota));
    assert_eq!(parse_response(400, b"{}"), Err(TranslateError::Quota));
    assert_eq!(parse_response(500, b"{}"), Err(TranslateError::BadResponse));
}

#[test]
fn winhttp_parse_https_url_and_error_mapping() {
    let (host, port, path) =
        parse_https_url("https://translate.googleapis.com/translate_a/single?client=gtx").unwrap();
    assert_eq!(host, "translate.googleapis.com");
    assert_eq!(port, 443);
    assert_eq!(path, "/translate_a/single?client=gtx");

    let (h2, p2, path2) = parse_https_url("https://127.0.0.1:8443?q=a").unwrap();
    assert_eq!(h2, "127.0.0.1");
    assert_eq!(p2, 8443);
    assert_eq!(path2, "/?q=a");

    assert_eq!(
        parse_https_url("http://example.com"),
        Err(HttpError::BadUrl)
    );
    assert_eq!(
        TranslateError::from(HttpError::from_win32(12002)),
        TranslateError::Timeout
    );
    assert_eq!(
        TranslateError::from(HttpError::from_win32(12007)),
        TranslateError::Network
    );
    assert_eq!(
        TranslateError::from(HttpError::from_win32(12029)),
        TranslateError::Network
    );
    assert_eq!(
        TranslateError::from(HttpError::BadUrl),
        TranslateError::BadResponse
    );
}

struct CountingStub {
    calls: Arc<AtomicUsize>,
    fail: bool,
}

impl Translator for CountingStub {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            Err(TranslateError::Network)
        } else {
            Ok(CandidateSet::new(vec![Candidate {
                text: format!("ok:{}", req.text),
                origin: Origin::Primary,
            }]))
        }
    }
}

#[test]
fn cached_translator_hits_and_skips_inner() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cached = CachedTranslator::new(CountingStub {
        calls: Arc::clone(&calls),
        fail: false,
    });
    let req = make_req(1, "Xin chào");

    let first = cached.translate(&req).unwrap();
    let second = cached.translate(&req).unwrap();
    assert_eq!(first, second);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(cached.cache_len(), 1);
}

#[test]
fn cached_translator_does_not_cache_errors() {
    let calls = Arc::new(AtomicUsize::new(0));
    let cached = CachedTranslator::new(CountingStub {
        calls: Arc::clone(&calls),
        fail: true,
    });
    let req = make_req(1, "Xin chào");

    assert_eq!(cached.translate(&req), Err(TranslateError::Network));
    assert_eq!(cached.translate(&req), Err(TranslateError::Network));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(cached.cache_len(), 0);
}

#[test]
fn worker_translates_and_exits_on_close() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (tx, rx, handle) = Worker::spawn(CountingStub {
        calls: Arc::clone(&calls),
        fail: false,
    });

    tx.send(make_req(7, "Xin chào")).unwrap();
    let out = rx.recv().unwrap();
    assert_eq!(out.epoch, Epoch(7));
    assert_eq!(out.result.unwrap().items[0].text, "ok:Xin chào");

    drop(tx);
    handle.join().unwrap();
}

struct BarrierStub {
    entered_tx: mpsc::Sender<()>,
    release_rx: mpsc::Receiver<()>,
}

impl Translator for BarrierStub {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        if req.epoch == Epoch(1) {
            let _ = self.entered_tx.send(());
            let _ = self.release_rx.recv();
        }
        Ok(CandidateSet::new(vec![Candidate {
            text: req.text.clone(),
            origin: Origin::Primary,
        }]))
    }
}

#[test]
fn worker_drains_queue_to_latest_request() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (tx, rx, handle) = Worker::spawn(BarrierStub {
        entered_tx,
        release_rx,
    });

    tx.send(make_req(1, "first")).unwrap();
    entered_rx.recv().unwrap();

    tx.send(make_req(2, "stale")).unwrap();
    tx.send(make_req(3, "latest")).unwrap();
    release_tx.send(()).unwrap();

    let r1 = rx.recv().unwrap();
    assert_eq!(r1.epoch, Epoch(1));

    let r2 = rx.recv().unwrap();
    assert_eq!(r2.epoch, Epoch(3));
    assert_eq!(r2.result.unwrap().items[0].text, "latest");

    drop(tx);
    handle.join().unwrap();
}

#[test]
fn winhttp_parse_proxy_valid() {
    assert_eq!(
        parse_proxy("http://127.0.0.1:8080"),
        Some("127.0.0.1:8080".to_string())
    );
    assert_eq!(
        parse_proxy("  HTTP://proxy.local:3128  "),
        Some("proxy.local:3128".to_string())
    );
}

#[test]
fn winhttp_parse_proxy_invalid() {
    assert_eq!(parse_proxy(""), None);
    assert_eq!(parse_proxy("https://proxy.local:8080"), None);
    assert_eq!(parse_proxy("http://proxy.local"), None);
    assert_eq!(parse_proxy("http://proxy.local:0"), None);
    assert_eq!(parse_proxy("http://proxy.local:99999"), None);
    assert_eq!(parse_proxy("http://proxy.local:8080/path"), None);
    assert_eq!(parse_proxy("http://:8080"), None);
}

#[test]
fn headers_format_has_chrome_accept_language_and_crlf() {
    let hdr = request_headers();
    assert!(hdr.contains("Chrome/122"));
    assert!(hdr.contains("Accept-Language: vi,en;q=0.8"));
    assert!(hdr.contains("Accept: */*"));
    assert!(hdr.ends_with("\r\n"));
    let lines: Vec<&str> = hdr.split("\r\n").collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[3].is_empty());
}

#[test]
fn throttle_delay_none_returns_zero() {
    let now = Instant::now();
    let min = Duration::from_millis(350);
    assert_eq!(delay_for(None, now, min), Duration::ZERO);
    let old = now - Duration::from_millis(400);
    assert_eq!(delay_for(Some(old), now, min), Duration::ZERO);
}

#[test]
fn throttle_delay_remaining_for_100ms_elapsed() {
    let now = Instant::now();
    let prev = now - Duration::from_millis(100);
    assert_eq!(
        delay_for(Some(prev), now, Duration::from_millis(350)),
        Duration::from_millis(250)
    );
}

#[test]
fn google_parse_403_quota_and_429_retry_after_1() {
    assert_eq!(
        parse_response_with_headers(403, "", b"{}"),
        Err(TranslateError::Quota)
    );
    assert_eq!(
        parse_response_with_headers(429, "Retry-After: 1\r\n", b"{}"),
        Err(TranslateError::RateLimited {
            retry_after_secs: Some(1),
        })
    );
}

#[test]
fn json_escape_string_handles_quotes_backslash_and_controls() {
    let raw = "a\"b\\c\n\r\t\u{0008}\u{000C}\u{0001} xin chào";
    let escaped = escape_json_string(raw);
    assert_eq!(escaped, r#"a\"b\\c\n\r\t\b\f\u0001 xin chào"#);
    let parsed = json::parse(&format!("\"{escaped}\"")).unwrap();
    assert_eq!(parsed, Value::String(raw.to_string()));
}

#[test]
fn bing_build_url_and_body_formats_from_auto_and_zh() {
    assert_eq!(
        BING_TRANSLATE_URL,
        "https://edge.microsoft.com/translate/translatetext"
    );
    assert_eq!(bing_lang_code(Language::Zh), "zh-Hans");
    assert_eq!(
        build_bing_url(
            BING_TRANSLATE_URL,
            LanguagePair::new(Language::Vi, Language::Zh),
            false
        ),
        format!("{BING_TRANSLATE_URL}?from=vi&to=zh-Hans")
    );
    assert_eq!(
        build_bing_url(
            BING_TRANSLATE_URL,
            LanguagePair::new(Language::Vi, Language::En),
            true
        ),
        format!("{BING_TRANSLATE_URL}?to=en")
    );
    let body = build_bing_body("a\"b\nc");
    assert_eq!(body, r#"["a\"b\nc"]"#);
    assert!(json::parse(&body).is_ok());
}

#[test]
fn bing_parse_detect_fixture_ignores_detected_language_and_sent_len() {
    let set = parse_bing_response(200, "", FIXTURE_BING_DETECT).unwrap();
    assert_eq!(set.items.len(), 1);
    assert_eq!(set.items[0].text, "Hello");
    assert_eq!(set.items[0].origin, Origin::Primary);
}

#[test]
fn bing_build_body_roundtrips_utf8_and_escapes_as_json_array() {
    let raw = "xin chào\n\"ok\"\\1";
    let body = build_bing_body(raw);
    assert_eq!(
        json::parse(&body).unwrap(),
        Value::Array(vec![Value::String(raw.to_string())])
    );
    assert_eq!(
        build_bing_url(
            BING_TRANSLATE_URL,
            LanguagePair::new(Language::Vi, Language::Ja),
            false
        ),
        "https://edge.microsoft.com/translate/translatetext?from=vi&to=ja"
    );
}

#[test]
fn bing_parse_ok_fixture() {
    let set = parse_bing_response(200, "", FIXTURE_BING_OK).unwrap();
    assert_eq!(set.items.len(), 1);
    assert_eq!(set.items[0].text, "hello");
    assert_eq!(set.items[0].origin, Origin::Primary);
}

#[test]
fn bing_parse_err_fixture_and_status_codes() {
    assert_eq!(
        parse_bing_response(200, "", FIXTURE_BING_ERR),
        Err(TranslateError::BadResponse)
    );
    assert_eq!(
        parse_bing_response(403, "", b"{}"),
        Err(TranslateError::Quota)
    );
    assert_eq!(
        parse_bing_response(429, "Retry-After: 5\r\n", b"{}"),
        Err(TranslateError::RateLimited {
            retry_after_secs: Some(5),
        })
    );
    assert_eq!(
        parse_bing_response(500, "", b"err"),
        Err(TranslateError::BadResponse)
    );
}

struct FakeOutcomeProvider {
    calls: Arc<AtomicUsize>,
    outcome: Result<String, TranslateError>,
}

impl Translator for FakeOutcomeProvider {
    fn translate(&self, _req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        match &self.outcome {
            Ok(text) => Ok(CandidateSet::new(vec![Candidate {
                text: text.clone(),
                origin: Origin::Primary,
            }])),
            Err(err) => Err(err.clone()),
        }
    }
}

#[test]
fn fallback_calls_secondary_on_quota() {
    assert!(should_fallback(&TranslateError::Quota));
    assert!(should_fallback(&TranslateError::RateLimited {
        retry_after_secs: Some(2),
    }));
    assert!(should_fallback(&TranslateError::Network));
    assert!(should_fallback(&TranslateError::Timeout));
    assert!(!should_fallback(&TranslateError::Unsupported));
    assert!(!should_fallback(&TranslateError::BadResponse));

    let p_calls = Arc::new(AtomicUsize::new(0));
    let s_calls = Arc::new(AtomicUsize::new(0));
    let translator = FallbackTranslator::new(
        FakeOutcomeProvider {
            calls: Arc::clone(&p_calls),
            outcome: Err(TranslateError::Quota),
        },
        FakeOutcomeProvider {
            calls: Arc::clone(&s_calls),
            outcome: Ok("hello".to_string()),
        },
    );
    let out = translator.translate(&make_req(1, "xin chào")).unwrap();
    assert_eq!(out.items[0].text, "hello");
    assert_eq!(p_calls.load(Ordering::SeqCst), 1);
    assert_eq!(s_calls.load(Ordering::SeqCst), 1);
}

#[test]
fn fallback_skips_secondary_on_unsupported_and_keeps_primary_error() {
    let p_calls = Arc::new(AtomicUsize::new(0));
    let s_calls = Arc::new(AtomicUsize::new(0));
    let unsupported = FallbackTranslator::new(
        FakeOutcomeProvider {
            calls: Arc::clone(&p_calls),
            outcome: Err(TranslateError::Unsupported),
        },
        FakeOutcomeProvider {
            calls: Arc::clone(&s_calls),
            outcome: Ok("hello".to_string()),
        },
    );
    assert_eq!(
        unsupported.translate(&make_req(1, "xin chào")),
        Err(TranslateError::Unsupported)
    );
    assert_eq!(p_calls.load(Ordering::SeqCst), 1);
    assert_eq!(s_calls.load(Ordering::SeqCst), 0);

    let p_calls2 = Arc::new(AtomicUsize::new(0));
    let s_calls2 = Arc::new(AtomicUsize::new(0));
    let both_fail = FallbackTranslator::new(
        FakeOutcomeProvider {
            calls: Arc::clone(&p_calls2),
            outcome: Err(TranslateError::Network),
        },
        FakeOutcomeProvider {
            calls: Arc::clone(&s_calls2),
            outcome: Err(TranslateError::BadResponse),
        },
    );
    assert_eq!(
        both_fail.translate(&make_req(2, "xin chào")),
        Err(TranslateError::Network)
    );
    assert_eq!(p_calls2.load(Ordering::SeqCst), 1);
    assert_eq!(s_calls2.load(Ordering::SeqCst), 1);
}

#[test]
fn circuit_breaker_opens_after_3_failures_and_probes_after_300s() {
    let t0 = Instant::now();
    let mut breaker = CircuitBreaker::new(3, Duration::from_secs(300));
    assert!(!breaker.should_use_secondary(t0));

    breaker.record_primary_err(t0);
    assert_eq!(breaker.consecutive_failures(), 1);
    assert!(!breaker.should_use_secondary(t0));

    breaker.record_primary_err(t0 + Duration::from_secs(1));
    assert_eq!(breaker.consecutive_failures(), 2);
    assert!(!breaker.should_use_secondary(t0 + Duration::from_secs(1)));

    let opened_at = t0 + Duration::from_secs(2);
    breaker.record_primary_err(opened_at);
    assert_eq!(breaker.consecutive_failures(), 3);
    assert!(breaker.should_use_secondary(opened_at + Duration::from_secs(299)));
    assert!(!breaker.should_use_secondary(opened_at + Duration::from_secs(300)));

    breaker.record_primary_err(opened_at + Duration::from_secs(300));
    assert!(breaker.should_use_secondary(opened_at + Duration::from_secs(599)));
    assert!(!breaker.should_use_secondary(opened_at + Duration::from_secs(600)));

    breaker.record_primary_ok();
    assert_eq!(breaker.consecutive_failures(), 0);
    assert!(!breaker.should_use_secondary(opened_at + Duration::from_secs(601)));

    let p_calls = Arc::new(AtomicUsize::new(0));
    let s_calls = Arc::new(AtomicUsize::new(0));
    let translator = FallbackTranslator::new(
        FakeOutcomeProvider {
            calls: Arc::clone(&p_calls),
            outcome: Err(TranslateError::Quota),
        },
        FakeOutcomeProvider {
            calls: Arc::clone(&s_calls),
            outcome: Ok("hello".to_string()),
        },
    );
    for epoch in 1..=4 {
        let out = translator.translate(&make_req(epoch, "xin chào")).unwrap();
        assert_eq!(out.items[0].text, "hello");
    }
    assert_eq!(p_calls.load(Ordering::SeqCst), 3);
    assert_eq!(s_calls.load(Ordering::SeqCst), 4);
}
