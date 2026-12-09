use std::fmt;

use crate::candidate::CandidateSet;
use crate::effect::TranslationRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    Network,
    Timeout,
    RateLimited { retry_after_secs: Option<u64> },
    Quota,
    BadResponse,
    Unsupported,
}

impl fmt::Display for TranslateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network => f.write_str("không có mạng"),
            Self::Timeout => f.write_str("quá thời gian"),
            Self::RateLimited { retry_after_secs } => match retry_after_secs {
                Some(secs) => write!(f, "chậm lại một chút ({secs}s)"),
                None => f.write_str("chậm lại một chút"),
            },
            Self::Quota => f.write_str("kiểm tra API key"),
            Self::BadResponse => f.write_str("phản hồi lạ"),
            Self::Unsupported => f.write_str("cặp ngôn ngữ này không hỗ trợ"),
        }
    }
}

impl std::error::Error for TranslateError {}

pub trait Translator {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError>;
}
