// Endpoint Bing Edge không chính thức, có thể đổi bất cứ lúc nào.

use tw_core::{
    Candidate, CandidateSet, Language, LanguagePair, Origin, TranslateError, TranslationRequest,
    Translator,
};

use crate::error::HttpError;
use crate::google::parse_retry_after;
use crate::json::{self, Value};
use crate::throttle::Throttle;
use crate::winhttp::HttpClient;

pub const BING_TRANSLATE_URL: &str = "https://edge.microsoft.com/translate/translatetext";

pub fn bing_lang_code(lang: Language) -> &'static str {
    match lang {
        Language::Vi => "vi",
        Language::En => "en",
        Language::Ja => "ja",
        Language::Ko => "ko",
        Language::Zh => "zh-Hans",
    }
}

pub fn build_bing_url(base_url: &str, pair: LanguagePair, detect_source: bool) -> String {
    let sep = if base_url.contains('?') { '&' } else { '?' };
    if detect_source {
        format!("{base_url}{sep}to={}", bing_lang_code(pair.target))
    } else {
        format!(
            "{base_url}{sep}from={}&to={}",
            bing_lang_code(pair.source),
            bing_lang_code(pair.target)
        )
    }
}

pub fn build_bing_body(text: &str) -> String {
    format!("[\"{}\"]", json::escape_json_string(text))
}

fn find_object_field<'a>(entries: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

pub fn parse_bing_response(
    status: u16,
    headers: &str,
    body: &[u8],
) -> Result<CandidateSet, TranslateError> {
    match status {
        403 => return Err(TranslateError::Quota),
        429 => {
            return Err(TranslateError::RateLimited {
                retry_after_secs: parse_retry_after(headers),
            });
        }
        200 => {}
        _ => return Err(TranslateError::BadResponse),
    }

    let text = std::str::from_utf8(body).map_err(|_| TranslateError::BadResponse)?;
    let root = json::parse(text).map_err(|_| TranslateError::BadResponse)?;
    let Value::Array(items) = root else {
        return Err(TranslateError::BadResponse);
    };
    let Some(Value::Object(entry)) = items.first() else {
        return Err(TranslateError::BadResponse);
    };
    let Some(Value::Array(translations)) = find_object_field(entry, "translations") else {
        return Err(TranslateError::BadResponse);
    };
    let Some(Value::Object(first_tr)) = translations.first() else {
        return Err(TranslateError::BadResponse);
    };
    let Some(Value::String(translated)) = find_object_field(first_tr, "text") else {
        return Err(TranslateError::BadResponse);
    };
    if translated.is_empty() {
        return Err(TranslateError::BadResponse);
    }

    Ok(CandidateSet::new(vec![Candidate {
        text: translated.clone(),
        origin: Origin::Primary,
    }]))
}

pub struct BingTranslator {
    client: HttpClient,
    translate_url: String,
    throttle: Throttle,
}

impl BingTranslator {
    pub fn new() -> Result<Self, HttpError> {
        Self::with_url(BING_TRANSLATE_URL)
    }

    pub fn with_url(translate_url: impl Into<String>) -> Result<Self, HttpError> {
        let client = HttpClient::new()?;
        Ok(Self {
            client,
            translate_url: translate_url.into(),
            throttle: Throttle::default(),
        })
    }
}

impl Translator for BingTranslator {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        if !req.detect_source && !req.pair.is_valid() {
            return Err(TranslateError::Unsupported);
        }
        let url = build_bing_url(&self.translate_url, req.pair, req.detect_source);
        let body = build_bing_body(&req.text);

        self.throttle.wait();
        let resp = self
            .client
            .post_json(
                &url,
                "Content-Type: application/json; charset=UTF-8\r\n",
                &body,
            )
            .map_err(TranslateError::from)?;
        parse_bing_response(resp.status, &resp.headers, &resp.body)
    }
}
