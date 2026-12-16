//! A dependency-free reader for the subset of TOML that method files use.
//!
//! The portable root workspace has no registry crates (see
//! `docs/planning/06-rust-stack-and-licenses.md` §4), so method files are
//! read by a small parser that covers exactly what the schema needs:
//!
//! * comments, blank lines and CRLF line endings,
//! * bare, quoted and dotted keys,
//! * basic strings (with escapes), literal strings, integers, floats,
//!   booleans, arrays and inline tables,
//! * tables (`[a.b]`) and arrays of tables (`[[a.b]]`).
//!
//! Anything outside that subset is a parse error with a line and a column, so
//! a broken file is rejected instead of being half-understood. Dates and
//! times are not supported: a method file has no use for them.

use std::collections::BTreeMap;
use std::fmt;

/// A TOML value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A string.
    String(String),
    /// An integer.
    Integer(i64),
    /// A floating point number.
    Float(f64),
    /// A boolean.
    Boolean(bool),
    /// An array of values.
    Array(Vec<Value>),
    /// A table of key/value pairs.
    Table(BTreeMap<String, Value>),
}

impl Value {
    /// The name of the type, for error messages.
    #[must_use]
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::String(_) => "string",
            Value::Integer(_) => "integer",
            Value::Float(_) => "float",
            Value::Boolean(_) => "boolean",
            Value::Array(_) => "array",
            Value::Table(_) => "table",
        }
    }

    /// The value as a string, if it is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    /// The value as an integer, if it is one.
    #[must_use]
    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Value::Integer(number) => Some(*number),
            _ => None,
        }
    }

    /// The value as a boolean, if it is one.
    #[must_use]
    pub fn as_boolean(&self) -> Option<bool> {
        match self {
            Value::Boolean(flag) => Some(*flag),
            _ => None,
        }
    }

    /// The value as an array, if it is one.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The value as a table, if it is one.
    #[must_use]
    pub fn as_table(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Table(table) => Some(table),
            _ => None,
        }
    }
}

/// A parse error, with the position where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub column: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Error {}

/// A parsed document: the root table.
pub type Document = BTreeMap<String, Value>;

/// Maximum size for a single human-authored method, configuration or policy document.
pub const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;

/// Maximum number of tables, key/value assignments and array elements in one document.
///
/// The parser checks duplicate and conflicting table paths while reading. This
/// cap bounds both its work and the allocations made for attacker-controlled
/// collections, in addition to the byte and nesting limits.
pub const MAX_DOCUMENT_ITEMS: usize = 2048;

/// Parse a TOML document.
pub fn parse(input: &str) -> Result<Document, Error> {
    if input.len() > MAX_DOCUMENT_BYTES {
        return Err(Error {
            line: 1,
            column: 1,
            message: format!("document exceeds {MAX_DOCUMENT_BYTES} bytes"),
        });
    }
    Parser::new(input).document()
}

/// One step of a key path: a table key or an array element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Segment {
    /// A table key.
    Key(String),
    /// The index of an element of an array of tables.
    Index(usize),
}

/// One key/value pair, with its fully qualified path.
#[derive(Debug, Clone)]
struct Entry {
    path: Vec<Segment>,
    value: Value,
}

/// The deepest array or inline table the parser accepts. The parser recurses
/// once per level, so without a bound a hostile file overflows the stack.
const MAX_DEPTH: usize = 64;

struct Parser<'a> {
    input: &'a str,
    pos: usize,
    line: usize,
    column: usize,
    depth: usize,
    items: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Parser {
            input,
            pos: 0,
            line: 1,
            column: 1,
            depth: 0,
            items: 0,
        }
    }

    /// Runs one level of nesting, refusing to go deeper than `MAX_DEPTH`.
    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        if self.depth >= MAX_DEPTH {
            return Err(self.error(format!(
                "the value is nested more than {MAX_DEPTH} levels deep"
            )));
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error {
            line: self.line,
            column: self.column,
            message: message.into(),
        }
    }

    /// Accounts for one syntactic item before allocating or comparing it.
    fn count_item(&mut self) -> Result<(), Error> {
        self.items += 1;
        if self.items > MAX_DOCUMENT_ITEMS {
            return Err(self.error(format!(
                "document exceeds the {MAX_DOCUMENT_ITEMS}-item limit"
            )));
        }
        Ok(())
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos..)?.chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.input
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(prefix))
    }

    fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            let _ = self.bump();
            true
        } else {
            false
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(' ') | Some('\t')) {
            let _ = self.bump();
        }
    }

    fn skip_comment(&mut self) {
        if self.peek() == Some('#') {
            while let Some(ch) = self.peek() {
                if ch == '\n' {
                    break;
                }
                let _ = self.bump();
            }
        }
    }

    /// Skips spaces, comments and line breaks.
    fn skip_blanks(&mut self) {
        loop {
            self.skip_spaces();
            match self.peek() {
                Some('#') => self.skip_comment(),
                Some('\n') | Some('\r') => {
                    let _ = self.bump();
                }
                _ => return,
            }
        }
    }

    /// Consumes the end of a line: only a comment may follow a value.
    fn finish_line(&mut self) -> Result<(), Error> {
        self.skip_spaces();
        self.skip_comment();
        match self.peek() {
            None => Ok(()),
            Some('\n') | Some('\r') => {
                let _ = self.bump();
                Ok(())
            }
            Some(_) => Err(self.error("unexpected characters after the value")),
        }
    }

    /// Parses the whole document.
    fn document(mut self) -> Result<Document, Error> {
        let mut entries: Vec<Entry> = Vec::new();
        let mut current: Vec<Segment> = Vec::new();
        // Every table or array element a header has opened, by full path.
        let mut headers: Vec<Vec<Segment>> = Vec::new();
        // Tables that a dotted key created implicitly (`a.b = 1` creates `a`).
        // TOML forbids a header from opening one of them later.
        let mut dotted: Vec<Vec<Segment>> = Vec::new();
        let mut arrays: BTreeMap<Vec<Segment>, usize> = BTreeMap::new();

        loop {
            self.skip_blanks();
            if self.peek().is_none() {
                break;
            }
            if self.peek() == Some('[') {
                let _ = self.bump();
                let is_array = self.eat('[');
                self.skip_spaces();
                let path: Vec<Segment> = self.key_path()?.into_iter().map(Segment::Key).collect();
                self.skip_spaces();
                if is_array {
                    if !self.eat(']') || !self.eat(']') {
                        return Err(self.error("expected ']]' to close the array of tables"));
                    }
                } else if !self.eat(']') {
                    return Err(self.error("expected ']' to close the table header"));
                }
                self.finish_line()?;
                self.count_item()?;
                // A header inside an array of tables belongs to the last
                // element of that array: `[[a]]` followed by `[[a.b]]` means
                // `b` inside the first element of `a`.
                let path = expand_path(&path, &arrays);
                if dotted.contains(&path) {
                    let name = render(&path);
                    return Err(self.error(format!("'{}' was defined by dotted keys", name)));
                }
                if is_array {
                    let count = arrays.entry(path.clone()).or_insert(0);
                    let index = *count;
                    *count += 1;
                    let mut element = path;
                    element.push(Segment::Index(index));
                    headers.push(element.clone());
                    // The element exists even when it has no keys, so the
                    // schema check sees the empty `[[rule]]` and not nothing.
                    entries.push(Entry {
                        path: element.clone(),
                        value: Value::Table(BTreeMap::new()),
                    });
                    current = element;
                } else {
                    if headers.contains(&path) {
                        return Err(
                            self.error(format!("table '{}' is defined twice", render(&path)))
                        );
                    }
                    if conflicts(&entries, &headers, &path, false) {
                        return Err(self.error(conflict_message(&path)));
                    }
                    headers.push(path.clone());
                    entries.push(Entry {
                        path: path.clone(),
                        value: Value::Table(BTreeMap::new()),
                    });
                    current = path;
                }
                continue;
            }

            let path = self.key_path()?;
            self.skip_spaces();
            if !self.eat('=') {
                return Err(self.error("expected '=' after the key"));
            }
            self.count_item()?;
            let value = self.value()?;
            self.finish_line()?;
            let mut full = current.clone();
            full.extend(path.into_iter().map(Segment::Key));
            if entries.iter().any(|entry| entry.path == full) {
                return Err(self.error(format!("duplicate key '{}'", render(&full))));
            }
            if conflicts(&entries, &headers, &full, true) {
                return Err(self.error(conflict_message(&full)));
            }
            for depth in current.len() + 1..full.len() {
                dotted.push(full.iter().take(depth).cloned().collect());
            }
            entries.push(Entry { path: full, value });
        }
        Ok(build_table(&entries))
    }

    /// Parses a dotted key path.
    fn key_path(&mut self) -> Result<Vec<String>, Error> {
        let mut path = Vec::new();
        loop {
            self.skip_spaces();
            // `build_table` recurses once per segment, so the length is bounded
            // like the nesting of values.
            if path.len() >= MAX_DEPTH {
                return Err(self.error(format!(
                    "the key is nested more than {MAX_DEPTH} levels deep"
                )));
            }
            path.push(self.key_part()?);
            self.skip_spaces();
            if self.eat('.') {
                continue;
            }
            return Ok(path);
        }
    }

    /// Parses one key, bare or quoted.
    fn key_part(&mut self) -> Result<String, Error> {
        match self.peek() {
            Some('"') => {
                let _ = self.bump();
                self.basic_string()
            }
            Some('\'') => {
                let _ = self.bump();
                self.literal_string()
            }
            Some(ch) if is_bare_key_char(ch) => {
                let mut out = String::new();
                while let Some(ch) = self.peek() {
                    if !is_bare_key_char(ch) {
                        break;
                    }
                    out.push(ch);
                    let _ = self.bump();
                }
                Ok(out)
            }
            _ => Err(self.error("expected a key")),
        }
    }

    /// Parses a value.
    fn value(&mut self) -> Result<Value, Error> {
        self.skip_spaces();
        match self.peek() {
            Some('"') => {
                let _ = self.bump();
                Ok(Value::String(self.basic_string()?))
            }
            Some('\'') => {
                let _ = self.bump();
                Ok(Value::String(self.literal_string()?))
            }
            Some('[') => {
                let _ = self.bump();
                Ok(Value::Array(self.nested(|p| p.array())?))
            }
            Some('{') => {
                let _ = self.bump();
                Ok(Value::Table(self.nested(|p| p.inline_table())?))
            }
            Some(ch) if ch == 't' || ch == 'f' => self.boolean(),
            Some(ch) if ch == '+' || ch == '-' || ch.is_ascii_digit() => self.number(),
            _ => Err(self.error("expected a value")),
        }
    }

    fn boolean(&mut self) -> Result<Value, Error> {
        if self.keyword("true") {
            Ok(Value::Boolean(true))
        } else if self.keyword("false") {
            Ok(Value::Boolean(false))
        } else {
            Err(self.error("expected 'true' or 'false'"))
        }
    }

    fn keyword(&mut self, word: &str) -> bool {
        if !self.starts_with(word) {
            return false;
        }
        for _ in 0..word.chars().count() {
            let _ = self.bump();
        }
        true
    }

    fn number(&mut self) -> Result<Value, Error> {
        let mut text = String::new();
        if matches!(self.peek(), Some('+') | Some('-')) {
            if let Some(sign) = self.bump() {
                text.push(sign);
            }
        }
        if self.starts_with("0x") || self.starts_with("0o") || self.starts_with("0b") {
            let radix = match self.peek_at(1) {
                Some('x') => 16,
                Some('o') => 8,
                _ => 2,
            };
            let _ = self.bump();
            let _ = self.bump();
            let mut digits = String::new();
            while let Some(ch) = self.peek() {
                if ch == '_' {
                    let _ = self.bump();
                    continue;
                }
                if ch.is_ascii_alphanumeric() {
                    digits.push(ch);
                    let _ = self.bump();
                } else {
                    break;
                }
            }
            let cleaned: String = digits.chars().filter(|c| *c != '_').collect();
            return i64::from_str_radix(&cleaned, radix)
                .map(Value::Integer)
                .map_err(|_| self.error("invalid integer"));
        }
        let mut is_float = false;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() || ch == '_' {
                text.push(ch);
                let _ = self.bump();
            } else if ch == '.' || ch == 'e' || ch == 'E' {
                is_float = true;
                text.push(ch);
                let _ = self.bump();
            } else if (ch == '+' || ch == '-') && (text.ends_with('e') || text.ends_with('E')) {
                text.push(ch);
                let _ = self.bump();
            } else {
                break;
            }
        }
        let cleaned: String = text.chars().filter(|c| *c != '_').collect();
        if cleaned.is_empty() {
            return Err(self.error("invalid number"));
        }
        if is_float {
            cleaned
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| self.error("invalid number"))
        } else {
            cleaned
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| self.error("invalid integer"))
        }
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.input.get(self.pos..)?.chars().nth(offset)
    }

    fn array(&mut self) -> Result<Vec<Value>, Error> {
        let mut items = Vec::new();
        loop {
            self.skip_blanks();
            if self.eat(']') {
                return Ok(items);
            }
            if self.peek().is_none() {
                return Err(self.error("unterminated array"));
            }
            self.count_item()?;
            items.push(self.value()?);
            self.skip_blanks();
            if self.eat(',') {
                continue;
            }
            if self.eat(']') {
                return Ok(items);
            }
            return Err(self.error("expected ',' or ']' in the array"));
        }
    }

    fn inline_table(&mut self) -> Result<BTreeMap<String, Value>, Error> {
        let mut entries: Vec<Entry> = Vec::new();
        self.skip_spaces();
        if self.eat('}') {
            return Ok(BTreeMap::new());
        }
        loop {
            self.skip_spaces();
            self.count_item()?;
            let path = self.key_path()?;
            self.skip_spaces();
            if !self.eat('=') {
                return Err(self.error("expected '=' in the inline table"));
            }
            let value = self.value()?;
            let full: Vec<Segment> = path.into_iter().map(Segment::Key).collect();
            // TOML forbids a key twice in one inline table; keeping the last
            // value would hide the mistake.
            if entries.iter().any(|entry| entry.path == full) {
                return Err(self.error(format!("duplicate key '{}'", render(&full))));
            }
            entries.push(Entry { path: full, value });
            self.skip_spaces();
            if self.eat(',') {
                continue;
            }
            if self.eat('}') {
                return Ok(build_table(&entries));
            }
            return Err(self.error("expected ',' or '}' in the inline table"));
        }
    }

    /// Parses the body of a basic string; the opening quote is consumed.
    fn basic_string(&mut self) -> Result<String, Error> {
        let mut out = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            if ch == '\n' {
                return Err(self.error("unterminated string"));
            }
            let _ = self.bump();
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let Some(escape) = self.bump() else {
                        return Err(self.error("unterminated escape sequence"));
                    };
                    match escape {
                        'b' => out.push('\u{0008}'),
                        't' => out.push('\t'),
                        'n' => out.push('\n'),
                        'f' => out.push('\u{000C}'),
                        'r' => out.push('\r'),
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'u' | 'U' => {
                            let width = if escape == 'u' { 4 } else { 8 };
                            let code = self.hex(width)?;
                            let Some(character) = char::from_u32(code) else {
                                return Err(self.error("invalid unicode escape"));
                            };
                            out.push(character);
                        }
                        other => {
                            return Err(self.error(format!("unknown escape sequence '\\{other}'")));
                        }
                    }
                }
                other => out.push(other),
            }
        }
    }

    /// Parses the body of a literal string; the opening quote is consumed.
    fn literal_string(&mut self) -> Result<String, Error> {
        let mut out = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return Err(self.error("unterminated string"));
            };
            if ch == '\n' {
                return Err(self.error("unterminated string"));
            }
            let _ = self.bump();
            match ch {
                '\'' => return Ok(out),
                other => out.push(other),
            }
        }
    }

    fn hex(&mut self, width: usize) -> Result<u32, Error> {
        let mut value = 0u32;
        for _ in 0..width {
            let Some(ch) = self.bump() else {
                return Err(self.error("truncated unicode escape"));
            };
            let Some(digit) = ch.to_digit(16) else {
                return Err(self.error("invalid hexadecimal digit"));
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }
}

fn is_bare_key_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

/// Renders a path for an error message.
fn render(path: &[Segment]) -> String {
    let mut out = String::new();
    for (index, segment) in path.iter().enumerate() {
        match segment {
            Segment::Key(name) => {
                if index > 0 {
                    out.push('.');
                }
                out.push_str(name);
            }
            Segment::Index(position) => {
                out.push_str(&format!("[{position}]"));
            }
        }
    }
    out
}

/// Whether a new entry at `path` clashes with an entry already read.
///
/// A value, or an inline table (which the file closes), cannot be given
/// children later. A `key = value` line cannot be the parent of an entry that
/// is already defined. A header may name a parent of an earlier table
/// (`[a.b]` then `[a]` is valid TOML). Known gap: a header that re-opens a
/// table made by dotted keys (`a.b = 1` then `[a]`) is not caught here.
fn conflicts(
    entries: &[Entry],
    headers: &[Vec<Segment>],
    path: &[Segment],
    key_value: bool,
) -> bool {
    entries.iter().any(|entry| {
        let other = entry.path.as_slice();
        let opened_by_header = headers.iter().any(|header| header.as_slice() == other);
        (path.len() > other.len() && path.starts_with(other) && !opened_by_header)
            || (key_value && other.len() > path.len() && other.starts_with(path))
            || (!key_value && other == path && !opened_by_header)
    })
}

fn conflict_message(path: &[Segment]) -> String {
    format!(
        "'{}' conflicts with a value or table of the same name",
        render(path)
    )
}

/// Builds the nested value of a group of entries.
fn build_value(entries: &[Entry]) -> Value {
    match entries.first().and_then(|entry| entry.path.first()) {
        Some(Segment::Index(_)) => Value::Array(build_array(entries)),
        _ => Value::Table(build_table(entries)),
    }
}

/// Expands a header path with the indices of the arrays it is inside.
///
/// `[[a]]` followed by `[[a.b]]` gives the path `a[0].b[0]`: the `b` belongs
/// to the last element of the array `a`. A header that is not inside an
/// array keeps its path.
fn expand_path(path: &[Segment], arrays: &BTreeMap<Vec<Segment>, usize>) -> Vec<Segment> {
    let mut expanded: Vec<Segment> = Vec::new();
    let last = path.len().saturating_sub(1);
    for (index, segment) in path.iter().enumerate() {
        expanded.push(segment.clone());
        if index == last {
            // The last key is the table or the array that is defined here,
            // so it has no index of its own yet.
            break;
        }
        let count = arrays.get(&expanded).copied().unwrap_or(0);
        if let Some(position) = count.checked_sub(1) {
            expanded.push(Segment::Index(position));
        }
    }
    expanded
}

/// Builds a table from entries that share a prefix.
fn build_table(entries: &[Entry]) -> BTreeMap<String, Value> {
    // The entries of one key are gathered from the whole list, in file order.
    // Grouping only adjacent entries would split `[[profile]]` elements that
    // are separated by another table, and the later group would overwrite the
    // earlier one.
    let mut groups: BTreeMap<String, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        if let Some(Segment::Key(name)) = entry.path.first() {
            groups.entry(name.clone()).or_default().push(entry);
        }
    }
    let mut table = BTreeMap::new();
    for (name, group) in groups {
        let value = match (group.len(), group.first()) {
            (1, Some(single)) if single.path.len() == 1 => single.value.clone(),
            _ => {
                let sub: Vec<Entry> = group
                    .iter()
                    .filter_map(|item| {
                        let rest = item.path.get(1..)?;
                        Some(Entry {
                            path: rest.to_vec(),
                            value: item.value.clone(),
                        })
                    })
                    .collect();
                build_value(&sub)
            }
        };
        table.insert(name, value);
    }
    table
}

/// Builds an array of tables from entries that share a prefix.
fn build_array(entries: &[Entry]) -> Vec<Value> {
    // Entries are gathered by position over the whole list, so one element's
    // keys are never split by the keys of another (see `build_table`).
    let mut positions: BTreeMap<usize, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        if let Some(Segment::Index(position)) = entry.path.first() {
            positions.entry(*position).or_default().push(entry);
        }
    }
    let mut items = Vec::new();
    for (_, group) in positions {
        let sub: Vec<Entry> = group
            .iter()
            .filter_map(|item| {
                let rest = item.path.get(1..)?;
                Some(Entry {
                    path: rest.to_vec(),
                    value: item.value.clone(),
                })
            })
            .collect();
        items.push(Value::Table(build_table(&sub)));
    }
    items
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{parse, Value};

    #[test]
    fn enforces_the_document_size_limit_at_its_boundary() {
        let exact = "#".repeat(super::MAX_DOCUMENT_BYTES);
        assert!(
            parse(&exact).is_ok(),
            "a document exactly at the limit is valid"
        );
        let oversized = "#".repeat(super::MAX_DOCUMENT_BYTES + 1);
        let error = parse(&oversized).expect_err("oversized document");
        assert!(error.message.contains("exceeds"), "{error}");
    }

    #[test]
    fn enforces_the_document_item_limit_at_its_boundary() {
        let exact = (0..super::MAX_DOCUMENT_ITEMS)
            .map(|index| format!("key{index} = 1\n"))
            .collect::<String>();
        assert!(
            parse(&exact).is_ok(),
            "a document exactly at the item limit is valid"
        );
        let oversized = format!("{exact}key{} = 1\n", super::MAX_DOCUMENT_ITEMS);
        let error = parse(&oversized).expect_err("too many items");
        assert!(error.message.contains("item limit"), "{error}");
    }

    #[test]
    fn array_elements_share_the_document_item_budget() {
        let at_limit = format!(
            "values = [{}]\n",
            vec!["0"; super::MAX_DOCUMENT_ITEMS - 1].join(",")
        );
        assert!(parse(&at_limit).is_ok(), "assignment plus values at limit");
        let over_limit = format!(
            "values = [{}]\n",
            vec!["0"; super::MAX_DOCUMENT_ITEMS].join(",")
        );
        let error = parse(&over_limit).expect_err("too many array elements");
        assert!(error.message.contains("item limit"), "{error}");
    }

    #[test]
    fn reads_a_table_of_scalars() {
        let document = parse("schema = 1\nid = \"telex\"\nrepeat = true\n").expect("document");
        assert_eq!(document.get("schema"), Some(&Value::Integer(1)));
        assert_eq!(
            document.get("id"),
            Some(&Value::String("telex".to_string()))
        );
        assert_eq!(document.get("repeat"), Some(&Value::Boolean(true)));
    }

    #[test]
    fn reads_an_array_of_tables_inside_an_array_of_tables() {
        // `[[profile.app]]` belongs to the last element of `profile`.
        let document = parse(
            "[[profile]]\nname = \"one\"\n\n[[profile.app]]\nname = \"Editor\"\n\n[[profile]]\nname = \"two\"\n\n[[profile.app]]\nname = \"Terminal\"\n",
        )
        .expect("document");
        let profiles = document
            .get("profile")
            .and_then(Value::as_array)
            .expect("profiles");
        assert_eq!(profiles.len(), 2);
        let first = profiles
            .first()
            .and_then(Value::as_table)
            .expect("first profile");
        let apps = first.get("app").and_then(Value::as_array).expect("apps");
        assert_eq!(apps.len(), 1);
        let app = apps.first().and_then(Value::as_table).expect("app");
        assert_eq!(app.get("name"), Some(&Value::String("Editor".to_string())));
        let second = profiles
            .get(1)
            .and_then(Value::as_table)
            .expect("second profile");
        assert_eq!(second.get("name"), Some(&Value::String("two".to_string())));
        let apps = second.get("app").and_then(Value::as_array).expect("apps");
        let app = apps.first().and_then(Value::as_table).expect("app");
        assert_eq!(
            app.get("name"),
            Some(&Value::String("Terminal".to_string()))
        );
    }

    #[test]
    fn reads_a_table_inside_an_array_of_tables() {
        let document =
            parse("[[profile]]\nname = \"one\"\n\n[profile.settings]\nmethod = \"vni\"\n")
                .expect("document");
        let profiles = document
            .get("profile")
            .and_then(Value::as_array)
            .expect("profiles");
        let profile = profiles.first().and_then(Value::as_table).expect("profile");
        let settings = profile
            .get("settings")
            .and_then(Value::as_table)
            .expect("settings");
        assert_eq!(
            settings.get("method"),
            Some(&Value::String("vni".to_string()))
        );
    }

    #[test]
    fn reads_comments_and_blank_lines() {
        let document = parse("# a comment\n\nid = \"x\" # trailing\n").expect("document");
        assert_eq!(document.get("id"), Some(&Value::String("x".to_string())));
    }

    #[test]
    fn reads_an_array_of_tables() {
        let document = parse(
            "[[rule]]\nkey = \"s\"\nkind = \"tone\"\n\n[[rule]]\nkey = \"w\"\nkind = \"shape\"\n",
        )
        .expect("document");
        let rules = document
            .get("rule")
            .and_then(Value::as_array)
            .expect("rules");
        assert_eq!(rules.len(), 2);
        let first = rules.first().and_then(Value::as_table).expect("first rule");
        assert_eq!(first.get("key"), Some(&Value::String("s".to_string())));
        let second = rules.get(1).and_then(Value::as_table).expect("second rule");
        assert_eq!(
            second.get("kind"),
            Some(&Value::String("shape".to_string()))
        );
    }

    #[test]
    fn reads_an_inline_table_and_an_array() {
        let document = parse("when = { has_vowel = true, bases = [\"a\", \"o\"] }\n").expect("doc");
        let when = document
            .get("when")
            .and_then(Value::as_table)
            .expect("when");
        assert_eq!(when.get("has_vowel"), Some(&Value::Boolean(true)));
        let bases = when.get("bases").and_then(Value::as_array).expect("bases");
        assert_eq!(bases.len(), 2);
    }

    #[test]
    fn reads_nested_tables_and_dotted_keys() {
        let document = parse("[a.b]\nc = 1\n\n[d]\ne.f = \"x\"\n").expect("document");
        let a = document.get("a").and_then(Value::as_table).expect("a");
        let b = a.get("b").and_then(Value::as_table).expect("b");
        assert_eq!(b.get("c"), Some(&Value::Integer(1)));
        let d = document.get("d").and_then(Value::as_table).expect("d");
        let e = d.get("e").and_then(Value::as_table).expect("e");
        assert_eq!(e.get("f"), Some(&Value::String("x".to_string())));
    }

    #[test]
    fn reads_escapes() {
        let document = parse("escape = \"\\\\\"\ntext = \"a\\tb\"\n").expect("document");
        assert_eq!(
            document.get("escape"),
            Some(&Value::String("\\".to_string()))
        );
        assert_eq!(
            document.get("text"),
            Some(&Value::String("a\tb".to_string()))
        );
    }

    #[test]
    fn rejects_a_missing_value() {
        let error = parse("id =\n").expect_err("error");
        assert_eq!(error.line, 1);
    }

    #[test]
    fn rejects_a_duplicate_key() {
        let error = parse("id = \"a\"\nid = \"b\"\n").expect_err("error");
        assert!(error.message.contains("duplicate"), "{}", error.message);
    }

    #[test]
    fn rejects_a_duplicate_table() {
        let error = parse("[a]\n[a]\n").expect_err("error");
        assert!(error.message.contains("twice"), "{}", error.message);
    }

    #[test]
    fn rejects_an_unterminated_string() {
        let error = parse("id = \"abc\n").expect_err("error");
        assert!(error.message.contains("unterminated"), "{}", error.message);
    }

    #[test]
    fn rejects_trailing_garbage() {
        let error = parse("id = \"a\" oops\n").expect_err("error");
        assert!(error.message.contains("unexpected"), "{}", error.message);
    }

    #[test]
    fn an_empty_array_element_is_kept() {
        // A `[[rule]]` with no keys is still a rule: the schema check must see
        // it, not a missing element.
        let document = parse("[[rule]]\n\n[[rule]]\nkey = \"s\"\n").expect("document");
        let rules = document
            .get("rule")
            .and_then(Value::as_array)
            .expect("rules");
        assert_eq!(rules.len(), 2);
        assert_eq!(
            rules.first().and_then(Value::as_table).map(BTreeMap::len),
            Some(0)
        );
    }

    #[test]
    fn an_empty_table_header_is_kept() {
        let document = parse("[settings]\n").expect("document");
        assert_eq!(
            document.get("settings"),
            Some(&Value::Table(BTreeMap::new()))
        );
    }

    #[test]
    fn interleaved_array_elements_are_all_kept() {
        // A table between two `[[profile]]` elements must not split the array.
        let document = parse(
            "[[profile]]\nname = \"one\"\n\n[meta]\nversion = 1\n\n[[profile]]\nname = \"two\"\n",
        )
        .expect("document");
        let profiles = document
            .get("profile")
            .and_then(Value::as_array)
            .expect("profiles");
        assert_eq!(profiles.len(), 2, "both profiles must be kept");
        assert_eq!(
            profiles
                .get(1)
                .and_then(Value::as_table)
                .and_then(|t| t.get("name")),
            Some(&Value::String("two".to_string()))
        );
    }

    #[test]
    fn a_duplicate_key_in_an_inline_table_is_rejected() {
        let error = parse("when = { has_vowel = true, has_vowel = false }\n")
            .expect_err("a duplicate key must not be silently replaced");
        assert!(error.to_string().contains("duplicate key"), "{error}");
    }

    #[test]
    fn nesting_is_bounded_not_a_stack_overflow() {
        let deep = format!("a = {}1{}\n", "[".repeat(200), "]".repeat(200));
        let error = parse(&deep).expect_err("too deep");
        assert!(error.message.contains("nested"), "{}", error.message);
        let shallow = format!("a = {}1{}\n", "[".repeat(8), "]".repeat(8));
        assert!(parse(&shallow).is_ok());
    }

    #[test]
    fn a_value_cannot_gain_children_and_a_key_cannot_parent_a_table() {
        // A scalar then a header below it, and the reverse.
        assert!(parse("a = 1\n[a.b]\nc = 2\n").is_err());
        assert!(parse("a.b = 1\na = 2\n").is_err());
        // An inline table is closed; a header cannot extend it.
        assert!(parse("t = { k = 1 }\n[t.more]\nv = 2\n").is_err());
        // A header cannot name a key that already holds a value.
        assert!(parse("[a]\nb = 1\n[a.b]\nc = 2\n").is_err());
        assert!(parse("when = true\n[when]\nh = 1\n").is_err());
    }

    #[test]
    fn a_table_made_by_dotted_keys_cannot_be_reopened_by_a_header() {
        assert!(parse("a.b = 1\n[a]\n").is_err());
        assert!(parse("[x]\na.b.c = 1\n[x.a.b]\n").is_err());
        // The header opens a different table under the same parent: valid.
        assert!(parse("[x]\na.b = 1\n[x.c]\nd = 2\n").is_ok());
        // A dotted key under a header table does not block the header's own parent.
        assert!(parse("[a.b]\nc.d = 1\n[a]\n").is_ok());
    }

    #[test]
    fn a_header_may_name_a_parent_after_its_child() {
        // Valid TOML: the parent table is opened after its child by a header.
        let document = parse("[a.b]\nx = 1\n[a]\ny = 2\n").expect("valid");
        assert!(document.contains_key("a"));
        // Dotted keys under one table, and tables under a header table, are fine too.
        assert!(parse("[t]\na.b = 1\na.c = 2\n[t.d]\ne = 3\n").is_ok());
    }

    #[test]
    fn a_dotted_key_longer_than_the_limit_is_refused() {
        let long = format!("{}x = 1\n", "a.".repeat(200));
        let error = parse(&long).expect_err("too long");
        assert!(error.message.contains("nested"), "{}", error.message);
        let short = format!("{}x = 1\n", "a.".repeat(8));
        assert!(parse(&short).is_ok());
    }
}
