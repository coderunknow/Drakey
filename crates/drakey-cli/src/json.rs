//! Minimal JSON reader for transcript replay.
//!
//! Only what the transcript format needs: objects, arrays, strings, numbers,
//! booleans and null. It is deliberately strict (trailing data, depth limit,
//! invalid escapes are errors) so a malformed recording fails loudly instead of
//! being silently ignored.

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
                    return Err(format!("leading zero in number at {}", self.pos));
                }
            }
            Some('1'..='9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("expected digit in number at {}", self.pos)),
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                return Err(format!("expected fractional digit at {}", self.pos));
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
                return Err(format!("expected exponent digit at {}", self.pos));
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
            return Err(format!("number out of range {text:?}"));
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
                    Some('u') => {
                        let first = self.parse_hex_quad()?;
                        let code = match first {
                            0xD800..=0xDBFF => {
                                if self.bump() != Some('\\') || self.bump() != Some('u') {
                                    return Err("high surrogate without low surrogate".to_string());
                                }
                                let second = self.parse_hex_quad()?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                0x10000
                                    + (((first as u32 - 0xD800) << 10) | (second as u32 - 0xDC00))
                            }
                            0xDC00..=0xDFFF => return Err("unexpected low surrogate".to_string()),
                            _ => first as u32,
                        };
                        let c = char::from_u32(code)
                            .ok_or_else(|| format!("invalid code point U+{code:04X}"))?;
                        out.push(c);
                    }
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
            if members.iter().any(|(existing, _)| existing == &key) {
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
        let error = parse("\"é\"x").expect_err("trailing data");
        assert!(error.contains("character offset 3"), "{error}");
    }

    #[test]
    fn accepts_surrogate_pairs_and_rejects_unpaired_surrogates() {
        assert_eq!(
            parse(r#""\uD83D\uDE00""#),
            Ok(Json::String("😀".to_string()))
        );
        assert!(parse(r#""\uD800""#).is_err());
        assert!(parse(r#""\uDC00""#).is_err());
        assert!(parse(r#""\uD800\u0041""#).is_err());
    }

    #[test]
    fn rejects_invalid_json_numbers_and_duplicate_keys() {
        for invalid in ["01", "-", "1.", "1e", "1e+", "1e9999", "{\"x\":1,\"x\":2}"] {
            assert!(parse(invalid).is_err(), "accepted {invalid:?}");
        }
        assert_eq!(parse("-0.25e+2"), Ok(Json::Number(-25.0)));
    }

    #[test]
    fn escapes_output() {
        assert_eq!(super::escape("a\"b\\c"), "a\\\"b\\\\c");
    }

    #[test]
    fn parses_escapes() {
        let value = parse("\"a\\\"b\\\\c\\nd\"").expect("valid string");
        assert_eq!(value, Json::String("a\"b\\c\nd".to_string()));
    }
}
