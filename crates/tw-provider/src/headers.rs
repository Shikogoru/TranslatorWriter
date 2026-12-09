pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
pub const ACCEPT_LANGUAGE: &str = "vi,en;q=0.8";
pub const ACCEPT: &str = "*/*";

pub fn request_headers() -> String {
    format!(
        "User-Agent: {USER_AGENT}\r\nAccept-Language: {ACCEPT_LANGUAGE}\r\nAccept: {ACCEPT}\r\n"
    )
}
