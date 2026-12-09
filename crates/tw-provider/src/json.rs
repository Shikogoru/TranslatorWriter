use std::fmt;

pub const MAX_DEPTH: usize = 64;

pub fn escape_json_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    UnexpectedEof,
    UnexpectedChar(usize),
    InvalidEscape(usize),
    InvalidNumber(usize),
    MaxDepthExceeded,
    TrailingData(usize),
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => f.write_str("JSON kết thúc sớm"),
            Self::UnexpectedChar(pos) => write!(f, "ký tự JSON không hợp lệ tại {pos}"),
            Self::InvalidEscape(pos) => write!(f, "escape JSON không hợp lệ tại {pos}"),
            Self::InvalidNumber(pos) => write!(f, "số JSON không hợp lệ tại {pos}"),
            Self::MaxDepthExceeded => f.write_str("JSON lồng quá sâu"),
            Self::TrailingData(pos) => write!(f, "dữ liệu dư sau JSON tại {pos}"),
        }
    }
}

impl std::error::Error for JsonError {}

pub fn parse(input: &str) -> Result<Value, JsonError> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(JsonError::TrailingData(parser.pos));
    }
    Ok(val)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, JsonError> {
        let b = self.peek().ok_or(JsonError::UnexpectedEof)?;
        self.pos += 1;
        Ok(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.skip_ws();
        let b = self.peek().ok_or(JsonError::UnexpectedEof)?;
        match b {
            b'n' => self.parse_literal(b"null", Value::Null),
            b't' => self.parse_literal(b"true", Value::Bool(true)),
            b'f' => self.parse_literal(b"false", Value::Bool(false)),
            b'"' => self.parse_string().map(Value::String),
            b'[' => self.parse_array(depth),
            b'{' => self.parse_object(depth),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(JsonError::UnexpectedChar(self.pos)),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], value: Value) -> Result<Value, JsonError> {
        let end = self.pos.saturating_add(lit.len());
        let slice = self.bytes.get(self.pos..end);
        if slice == Some(lit) {
            self.pos = end;
            Ok(value)
        } else {
            Err(JsonError::UnexpectedChar(self.pos))
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth >= MAX_DEPTH {
            return Err(JsonError::MaxDepthExceeded);
        }
        self.pos += 1;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_ws();
            match self.next_byte()? {
                b',' => {}
                b']' => return Ok(Value::Array(items)),
                _ => return Err(JsonError::UnexpectedChar(self.pos.saturating_sub(1))),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth >= MAX_DEPTH {
            return Err(JsonError::MaxDepthExceeded);
        }
        self.pos += 1;
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(JsonError::UnexpectedChar(self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(JsonError::UnexpectedChar(self.pos.saturating_sub(1)));
            }
            let val = self.parse_value(depth + 1)?;
            entries.push((key, val));
            self.skip_ws();
            match self.next_byte()? {
                b',' => {}
                b'}' => return Ok(Value::Object(entries)),
                _ => return Err(JsonError::UnexpectedChar(self.pos.saturating_sub(1))),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        if self.next_byte()? != b'"' {
            return Err(JsonError::UnexpectedChar(self.pos.saturating_sub(1)));
        }
        let mut out = String::new();
        loop {
            let b = self.next_byte()?;
            match b {
                b'"' => return Ok(out),
                b'\\' => self.parse_escape(&mut out)?,
                0x00..=0x1F => return Err(JsonError::UnexpectedChar(self.pos.saturating_sub(1))),
                0x20..=0x7F => out.push(char::from(b)),
                _ => {
                    // Đọc nguyên ký tự UTF-8 nhiều byte để không tách nhầm byte giữa chừng.
                    let start = self.pos - 1;
                    let tail = self.bytes.get(start..).ok_or(JsonError::UnexpectedEof)?;
                    let s =
                        std::str::from_utf8(tail).map_err(|_| JsonError::UnexpectedChar(start))?;
                    let ch = s.chars().next().ok_or(JsonError::UnexpectedEof)?;
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
    }

    fn parse_escape(&mut self, out: &mut String) -> Result<(), JsonError> {
        let esc_pos = self.pos;
        match self.next_byte()? {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{0008}'),
            b'f' => out.push('\u{000C}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let code = self.parse_hex4()?;
                if (0xD800..=0xDBFF).contains(&code) {
                    if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                        return Err(JsonError::InvalidEscape(esc_pos));
                    }
                    let low = self.parse_hex4()?;
                    if !(0xDC00..=0xDFFF).contains(&low) {
                        return Err(JsonError::InvalidEscape(esc_pos));
                    }
                    let cp = 0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                    let ch = char::from_u32(cp).ok_or(JsonError::InvalidEscape(esc_pos))?;
                    out.push(ch);
                } else if (0xDC00..=0xDFFF).contains(&code) {
                    return Err(JsonError::InvalidEscape(esc_pos));
                } else {
                    let ch =
                        char::from_u32(u32::from(code)).ok_or(JsonError::InvalidEscape(esc_pos))?;
                    out.push(ch);
                }
            }
            _ => return Err(JsonError::InvalidEscape(esc_pos)),
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonError> {
        let err_pos = self.pos;
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(JsonError::InvalidEscape(err_pos)),
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(JsonError::InvalidNumber(start)),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidNumber(start));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(JsonError::InvalidNumber(start));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let slice = self
            .bytes
            .get(start..self.pos)
            .ok_or(JsonError::InvalidNumber(start))?;
        let text = std::str::from_utf8(slice).map_err(|_| JsonError::InvalidNumber(start))?;
        let num: f64 = text.parse().map_err(|_| JsonError::InvalidNumber(start))?;
        if !num.is_finite() {
            return Err(JsonError::InvalidNumber(start));
        }
        Ok(Value::Number(num))
    }
}
