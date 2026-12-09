use crate::error::HttpError;
use crate::ffi::{self, Handle};
use crate::headers;

const TIMEOUT_MS: i32 = 3000;
const READ_CHUNK_SIZE: usize = 8192;
const USER_AGENT: &str = concat!("TranslatorWriter/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: String,
    pub body: Vec<u8>,
}

pub fn parse_https_url(url: &str) -> Result<(&str, u16, String), HttpError> {
    if url.contains(['\0', '\r', '\n', ' ']) {
        return Err(HttpError::BadUrl);
    }
    let rest = url.strip_prefix("https://").ok_or(HttpError::BadUrl)?;
    let rest = rest.split('#').next().unwrap_or(rest);

    let split_pos = rest.find(['/', '?']);
    let (authority, path_and_query) = match split_pos {
        Some(idx) => {
            let auth = rest.get(..idx).ok_or(HttpError::BadUrl)?;
            let tail = rest.get(idx..).ok_or(HttpError::BadUrl)?;
            if tail.starts_with('?') {
                (auth, format!("/{tail}"))
            } else {
                (auth, tail.to_string())
            }
        }
        None => (rest, "/".to_string()),
    };

    if authority.is_empty() || authority.contains('@') {
        return Err(HttpError::BadUrl);
    }

    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let close_idx = after_open.find(']').ok_or(HttpError::BadUrl)?;
        let host_part = after_open.get(..close_idx).ok_or(HttpError::BadUrl)?;
        let rem = after_open.get(close_idx + 1..).unwrap_or("");
        if host_part.is_empty() {
            return Err(HttpError::BadUrl);
        }
        if rem.is_empty() {
            (host_part, 443)
        } else if let Some(port_str) = rem.strip_prefix(':') {
            (host_part, parse_port(port_str)?)
        } else {
            return Err(HttpError::BadUrl);
        }
    } else if let Some((host_part, port_str)) = authority.rsplit_once(':') {
        if host_part.is_empty() || host_part.contains(':') {
            return Err(HttpError::BadUrl);
        }
        (host_part, parse_port(port_str)?)
    } else {
        (authority, 443)
    };

    Ok((host, port, path_and_query))
}

fn parse_port(port_str: &str) -> Result<u16, HttpError> {
    let port: u16 = port_str.parse().map_err(|_| HttpError::BadUrl)?;
    if port == 0 {
        return Err(HttpError::BadUrl);
    }
    Ok(port)
}

pub fn parse_proxy(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let prefix = trimmed.get(..7)?;
    if !prefix.eq_ignore_ascii_case("http://") {
        return None;
    }
    let host_port = trimmed.get(7..)?;
    if host_port.is_empty()
        || host_port
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '/')
    {
        return None;
    }
    let (host, port_str) = host_port.rsplit_once(':')?;
    if host.is_empty() || host.contains(':') {
        return None;
    }
    let port: u16 = port_str.parse().ok()?;
    if port == 0 {
        return None;
    }
    Some(format!("{host}:{port}"))
}

pub struct HttpClient {
    session: Handle,
}

impl HttpClient {
    pub fn new() -> Result<Self, HttpError> {
        let session = ffi::open_session(USER_AGENT).map_err(HttpError::from_win32)?;
        ffi::set_timeouts(&session, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS)
            .map_err(HttpError::from_win32)?;
        if let Some(proxy) = std::env::var("TW_PROXY")
            .ok()
            .and_then(|raw| parse_proxy(&raw))
        {
            ffi::set_proxy(&session, &proxy).map_err(HttpError::from_win32)?;
        }
        Ok(Self { session })
    }

    pub fn get(&self, url: &str) -> Result<HttpResponse, HttpError> {
        self.send_and_read("GET", url, "", None)
    }

    pub fn post_json(
        &self,
        url: &str,
        extra_headers: &str,
        body: &str,
    ) -> Result<HttpResponse, HttpError> {
        self.send_and_read("POST", url, extra_headers, Some(body.as_bytes()))
    }

    fn send_and_read(
        &self,
        verb: &str,
        url: &str,
        extra_headers: &str,
        body: Option<&[u8]>,
    ) -> Result<HttpResponse, HttpError> {
        let (host, port, path_and_query) = parse_https_url(url)?;
        let conn = ffi::connect(&self.session, host, port).map_err(HttpError::from_win32)?;
        let req =
            ffi::open_request(&conn, verb, &path_and_query, true).map_err(HttpError::from_win32)?;
        ffi::add_request_headers(&req, &headers::request_headers())
            .map_err(HttpError::from_win32)?;
        if !extra_headers.is_empty() {
            ffi::add_request_headers(&req, extra_headers).map_err(HttpError::from_win32)?;
        }
        ffi::set_timeouts(&req, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS)
            .map_err(HttpError::from_win32)?;
        match body {
            Some(bytes) => ffi::send_request_with_body(&req, bytes),
            None => ffi::send_request(&req),
        }
        .map_err(HttpError::from_win32)?;
        ffi::receive_response(&req).map_err(HttpError::from_win32)?;

        let status = ffi::query_status_code(&req).map_err(HttpError::from_win32)?;
        let headers = ffi::query_raw_headers(&req).unwrap_or_default();

        let mut resp_body = Vec::new();
        let mut chunk = [0u8; READ_CHUNK_SIZE];
        loop {
            let n = ffi::read_data(&req, &mut chunk).map_err(HttpError::from_win32)?;
            if n == 0 {
                break;
            }
            if let Some(read_slice) = chunk.get(..n) {
                resp_body.extend_from_slice(read_slice);
            }
        }

        Ok(HttpResponse {
            status,
            headers,
            body: resp_body,
        })
    }
}
