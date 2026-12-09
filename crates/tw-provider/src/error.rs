use std::fmt;

use tw_core::TranslateError;

use crate::ffi::{
    ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_TIMEOUT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpError {
    Network,
    Timeout,
    BadUrl,
}

impl HttpError {
    pub fn from_win32(code: u32) -> Self {
        match code {
            ERROR_WINHTTP_TIMEOUT => Self::Timeout,
            ERROR_WINHTTP_NAME_NOT_RESOLVED | ERROR_WINHTTP_CANNOT_CONNECT => Self::Network,
            _ => Self::Network,
        }
    }
}

impl From<HttpError> for TranslateError {
    fn from(err: HttpError) -> Self {
        match err {
            HttpError::Timeout => Self::Timeout,
            HttpError::Network => Self::Network,
            HttpError::BadUrl => Self::BadResponse,
        }
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network => f.write_str("lỗi mạng"),
            Self::Timeout => f.write_str("quá thời gian"),
            Self::BadUrl => f.write_str("URL không hợp lệ"),
        }
    }
}

impl std::error::Error for HttpError {}
