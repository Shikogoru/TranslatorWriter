use tw_core::{
    Candidate, CandidateSet, LanguagePair, Origin, TranslateError, TranslationRequest, Translator,
};

use crate::error::HttpError;
use crate::json::{self, Value};
use crate::throttle::Throttle;
use crate::urlenc::percent_encode;
use crate::winhttp::HttpClient;

pub const DEFAULT_BASE_URL: &str = "https://translate.googleapis.com/translate_a/single";
const MAX_CANDIDATES: usize = 6;

pub fn build_query(pair: LanguagePair, text: &str, detect_source: bool) -> String {
    let sl = if detect_source {
        "auto"
    } else {
        pair.source.google_code()
    };
    format!(
        "client=gtx&sl={}&tl={}&dt=t&dt=bd&q={}",
        sl,
        pair.target.google_code(),
        percent_encode(text)
    )
}

pub fn build_url(pair: LanguagePair, text: &str) -> String {
    build_url_with_base(DEFAULT_BASE_URL, pair, text)
}

pub fn build_url_with_base(base_url: &str, pair: LanguagePair, text: &str) -> String {
    build_url_with_base_and_detect(base_url, pair, text, false)
}

pub fn build_url_with_base_and_detect(
    base_url: &str,
    pair: LanguagePair,
    text: &str,
    detect_source: bool,
) -> String {
    let sep = if base_url.contains('?') { '&' } else { '?' };
    format!("{base_url}{sep}{}", build_query(pair, text, detect_source))
}

pub fn parse_response(status: u16, body: &[u8]) -> Result<CandidateSet, TranslateError> {
    parse_response_with_headers(status, "", body)
}

pub fn parse_response_with_headers(
    status: u16,
    headers: &str,
    body: &[u8],
) -> Result<CandidateSet, TranslateError> {
    match status {
        429 => {
            return Err(TranslateError::RateLimited {
                retry_after_secs: parse_retry_after(headers),
            });
        }
        400 | 403 => return Err(TranslateError::Quota),
        200 => {}
        _ => return Err(TranslateError::BadResponse),
    }

    let text = std::str::from_utf8(body).map_err(|_| TranslateError::BadResponse)?;
    let root = json::parse(text).map_err(|_| TranslateError::BadResponse)?;
    let Value::Array(top) = root else {
        return Err(TranslateError::BadResponse);
    };

    let mut items = Vec::new();
    let mut primary = String::new();
    if let Some(Value::Array(sentences)) = top.first() {
        for entry in sentences {
            if let Value::Array(parts) = entry {
                if let Some(Value::String(chunk)) = parts.first() {
                    primary.push_str(chunk);
                }
            }
        }
    }
    if !primary.is_empty() {
        items.push(Candidate {
            text: primary,
            origin: Origin::Primary,
        });
    }

    // Mục arr[1] thường là null; khi là mảng từ điển thì lấy thêm term làm Dictionary.
    if let Some(Value::Array(groups)) = top.get(1) {
        for group in groups {
            if items.len() >= MAX_CANDIDATES {
                break;
            }
            let Value::Array(cols) = group else {
                continue;
            };
            let Some(Value::Array(terms)) = cols.get(1) else {
                continue;
            };
            for term in terms {
                if items.len() >= MAX_CANDIDATES {
                    break;
                }
                if let Value::String(word) = term {
                    if !word.is_empty() && !items.iter().any(|c| c.text == *word) {
                        items.push(Candidate {
                            text: word.clone(),
                            origin: Origin::Dictionary,
                        });
                    }
                }
            }
        }
    }

    if items.is_empty() {
        return Err(TranslateError::BadResponse);
    }
    Ok(CandidateSet::new(items))
}

pub(crate) fn parse_retry_after(headers: &str) -> Option<u64> {
    for line in headers.lines() {
        let Some((name, val)) = line.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("retry-after") {
            return val.trim().parse::<u64>().ok();
        }
    }
    None
}

pub struct GoogleTranslator {
    client: HttpClient,
    base_url: String,
    throttle: Throttle,
}

impl GoogleTranslator {
    pub fn new() -> Result<Self, HttpError> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, HttpError> {
        let client = HttpClient::new()?;
        Ok(Self {
            client,
            base_url: base_url.into(),
            throttle: Throttle::default(),
        })
    }
}

impl Translator for GoogleTranslator {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        if !req.detect_source && !req.pair.is_valid() {
            return Err(TranslateError::Unsupported);
        }
        let url =
            build_url_with_base_and_detect(&self.base_url, req.pair, &req.text, req.detect_source);
        self.throttle.wait();
        let resp = self.client.get(&url).map_err(TranslateError::from)?;
        match parse_response_with_headers(resp.status, &resp.headers, &resp.body) {
            Err(TranslateError::RateLimited { retry_after_secs }) => {
                let wait_secs = retry_after_secs.unwrap_or(2).min(2);
                if wait_secs > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(wait_secs));
                }
                self.throttle.wait();
                let retry = self.client.get(&url).map_err(TranslateError::from)?;
                parse_response_with_headers(retry.status, &retry.headers, &retry.body)
            }
            other => other,
        }
    }
}
