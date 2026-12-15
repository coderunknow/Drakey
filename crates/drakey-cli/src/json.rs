//! Minimal JSON reader for transcript replay.
//!
//! Only what the transcript format needs: objects, arrays, strings, numbers,
//! booleans and null. It is deliberately strict (trailing data, depth limit,
//! invalid escapes are errors) so a malformed recording fails loudly instead of
//! being silently ignored.

use std::collections::HashSet;

/// A parsed JSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Look up an object member.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// String contents, if this is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }

    /// Integer value, if this is a non-negative whole number that fits `u64`.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Number(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= 9_007_199_254_740_992.0 => {
                Some(*n as u64)
            }
            _ => None,
        }
    }

    /// Boolean value, if this is a boolean.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Array items, if this is an array.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }
}

const MAX_DEPTH: usize = 32;
const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\r' | '\n')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        match self.bump() {
            Some(c) if c == expected => Ok(()),
            Some(c) => Err(format!(
                "expected {expected:?}, found {c:?} at {}",
                self.pos
            )),
            None => Err(format!("expected {expected:?}, found end of input")),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return Err("nesting too deep".to_string());
        }
        self.skip_whitespace();
        match self.peek() {
            Some('{') => self.parse_object(depth),
            Some('[') => self.parse_array(depth),
            Some('"') => self.parse_string().map(Json::String),
            Some('t') => self.parse_literal("true", Json::Bool(true)),
            Some('f') => self.parse_literal("false", Json::Bool(false)),
            Some('n') => self.parse_literal("null", Json::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
            Some(c) => Err(format!("unexpected {c:?} at {}", self.pos)),
            None => Err("unexpected end of input".to_string()),
        }
    }

    fn parse_literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        for expected in word.chars() {
            self.expect(expected)?;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        match self.peek() {
            Some('0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    return Err("leading zero in number".to_string());
                }
            }
            Some('1'..='9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return Err("expected a digit in number".to_string()),
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err("expected a digit after decimal point".to_string());
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err("expected a digit in exponent".to_string());
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text: String = self
            .chars
            .get(start..self.pos)
            .unwrap_or(&[])
            .iter()
            .collect();
        let number = text
            .parse::<f64>()
            .map_err(|_| format!("invalid number {text:?}"))?;
        if !number.is_finite() {
            return Err(format!("number {text:?} is outside the supported range"));
        }
        Ok(Json::Number(number))
    }

    fn parse_hex_quad(&mut self) -> Result<u16, String> {
        let mut code = 0u16;
        for _ in 0..4 {
            let digit = self
                .bump()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| "invalid \\u escape".to_string())?;
            code = code * 16 + digit as u16;
        }
        Ok(code)
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        let first = self.parse_hex_quad()?;
        match first {
            0xD800..=0xDBFF => {
                if self.bump() != Some('\\') || self.bump() != Some('u') {
                    return Err("high surrogate must be followed by a low surrogate".to_string());
                }
                let second = self.parse_hex_quad()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err("high surrogate must be followed by a low surrogate".to_string());
                }
                let scalar =
                    0x10000 + (((u32::from(first) - 0xD800) << 10) | (u32::from(second) - 0xDC00));
                char::from_u32(scalar).ok_or_else(|| "invalid Unicode scalar value".to_string())
            }
            0xDC00..=0xDFFF => Err("unpaired low surrogate".to_string()),
            _ => char::from_u32(u32::from(first))
                .ok_or_else(|| format!("invalid code point U+{first:04X}")),
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            match self.bump() {
                Some('"') => return Ok(out),
                Some('\\') => match self.bump() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => out.push(self.parse_unicode_escape()?),
                    Some(c) => return Err(format!("invalid escape \\{c}")),
                    None => return Err("unterminated escape".to_string()),
                },
                Some(c) if (c as u32) < 0x20 => {
                    return Err(format!(
                        "raw control character U+{:04X} in string",
                        c as u32
                    ))
                }
                Some(c) => out.push(c),
                None => return Err("unterminated string".to_string()),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, String> {
        self.expect('[')?;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value(depth + 1)?);
            self.skip_whitespace();
            match self.bump() {
                Some(',') => continue,
                Some(']') => return Ok(Json::Array(items)),
                _ => return Err("expected , or ] in array".to_string()),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, String> {
        self.expect('{')?;
        let mut members = Vec::new();
        let mut keys = HashSet::new();
        self.skip_whitespace();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Json::Object(members));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(':')?;
            if !keys.insert(key.clone()) {
                return Err(format!("duplicate object key {key:?}"));
            }
            let value = self.parse_value(depth + 1)?;
            members.push((key, value));
            self.skip_whitespace();
            match self.bump() {
                Some(',') => continue,
                Some('}') => return Ok(Json::Object(members)),
                _ => return Err("expected , or } in object".to_string()),
            }
        }
    }
}

/// Parse one JSON document.
pub fn parse(text: &str) -> Result<Json, String> {
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err(format!("JSON document exceeds {MAX_DOCUMENT_BYTES} bytes"));
    }
    let mut parser = Parser {
        chars: text.chars().collect(),
        pos: 0,
    };
    let value = parser.parse_value(0)?;
    parser.skip_whitespace();
    if parser.pos != parser.chars.len() {
        return Err(format!("trailing data at character offset {}", parser.pos));
    }
    Ok(value)
}

/// Escape a string for JSON output.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{parse, Json};

    #[test]
    fn parses_the_transcript_shape() {
        let text = r#"{"seq":9,"key":{"ch":"j"},"expect":{"consumed":true,"effects":[{"t":"replace","del":2,"text":"ệt"}]}}"#;
        let value = parse(text).expect("valid json");
        let key = value
            .get("key")
            .and_then(|k| k.get("ch"))
            .and_then(Json::as_str);
        assert_eq!(key, Some("j"));
        let effects = value
            .get("expect")
            .and_then(|e| e.get("effects"))
            .and_then(Json::as_array)
            .expect("effects");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects_first_text(effects), Some("ệt"));
    }

    fn effects_first_text(effects: &[Json]) -> Option<&str> {
        effects
            .first()
            .and_then(|e| e.get("text"))
            .and_then(Json::as_str)
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(parse("{").is_err());
        assert!(parse("{}x").is_err());
        assert!(parse(r#"{"a":"unterminated}"#).is_err());
        assert!(parse("[] []").is_err());
    }

    #[test]
    fn escapes_output() {
        assert_eq!(super::escape("a\"b\\c"), "a\\\"b\\\\c");
    }

    #[test]
    fn parses_escapes_and_surrogate_pairs() {
        let value = parse("\"a\\\"b\\\\c\\nd\\uD83D\\uDE80\"").expect("valid string");
        assert_eq!(value, Json::String("a\"b\\c\nd🚀".to_string()));
        assert!(parse(r#""\uD800""#).is_err());
        assert!(parse(r#""\uDC00""#).is_err());
        assert!(parse(r#""\uD800\u0041""#).is_err());
    }

    #[test]
    fn rejects_non_json_numbers_and_duplicate_object_members() {
        for invalid in ["01", "-01", "1.", ".1", "1e", "1e+", "+1", "--1", "1e9999"] {
            assert!(parse(invalid).is_err(), "accepted {invalid:?}");
        }
        assert!(parse(r#"{"seq":1,"seq":2}"#).is_err());
    }

    #[test]
    fn rejects_documents_over_the_resource_limit() {
        let input = format!("\"{}\"", "x".repeat(super::MAX_DOCUMENT_BYTES));
        assert!(parse(&input).is_err());
    }

    #[test]
    fn accepts_valid_number_forms() {
        for valid in ["0", "-0", "12", "-12.5", "1e10", "-2.5E-3"] {
            assert!(parse(valid).is_ok(), "rejected {valid:?}");
        }
    }

    #[test]
    fn parses_basic_escapes() {
        let value = parse("\"a\\\"b\\\\c\\nd\"").expect("valid string");
        assert_eq!(value, Json::String("a\"b\\c\nd".to_string()));
    }
}
