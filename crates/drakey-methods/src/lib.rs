//! Loading a method from a file.
//!
//! A method is *data* (ADR-0006 in `docs/planning/12-adrs.md`): the schema of
//! `docs/planning/08-spec-methods.md` §3 describes a method as a list of
//! rules, and this crate turns such a file into a [`MethodSpec`] that the
//! engine interprets. The engine itself does not change: a method that was
//! loaded at run time behaves exactly like a built-in one.
//!
//! The crate has no external dependencies: the TOML reader in [`toml`] is
//! part of the crate, so a method file can never pull code into the process.
//!
//! # Example
//!
//! ```no_run
//! let method = drakey_methods::load("schema = 1\nid = \"demo\"\n").unwrap();
//! println!("{}", method.spec.id);
//! ```

pub mod toml;

use std::collections::BTreeMap;
use std::fmt;

use drakey_core::letter::{decompose, Shape};
use drakey_core::method::Method;
use drakey_core::spec::{MethodSpec, Rule};
use drakey_core::tone::Tone;

use crate::toml::Value;

/// The schema version this loader reads.
pub const SCHEMA_VERSION: i64 = 1;

/// Fields a method file may set.
const METHOD_FIELDS: &[&str] = &[
    "schema",
    "id",
    "name",
    "description",
    "language",
    "escape_char",
    "repeat_cancels",
    "override",
    "rule",
];

/// Fields a rule may set.
const RULE_FIELDS: &[&str] = &["key", "kind", "tone", "shape", "text", "when", "priority"];

/// A method file that was read, checked and turned into a spec.
#[derive(Debug, Clone)]
pub struct MethodFile {
    /// The stable identifier of the method.
    pub id: String,
    /// The display name; the identifier when the file does not set one.
    pub name: String,
    /// The description, if the file has one.
    pub description: Option<String>,
    /// The language tag, if the file has one.
    pub language: Option<String>,
    /// The rules, in evaluation order.
    pub spec: MethodSpec,
    /// Findings that do not stop the method from loading.
    pub warnings: Vec<String>,
}

impl MethodFile {
    /// The rules of the method.
    #[must_use]
    pub fn spec(&self) -> &MethodSpec {
        &self.spec
    }
}

/// A problem that stops a method file from loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// What went wrong.
    pub message: String,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Error {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The kind of a rule, with the data it needs.
#[derive(Debug, Clone)]
enum Kind {
    /// Set or toggle a tone.
    Tone { tone: Tone },
    /// Shape a vowel.
    Shape {
        choice: ShapeChoice,
        bases: Option<Vec<char>>,
    },
    /// Insert a letter when the word is empty.
    Insert { base: char, shape: Shape },
    /// Append a letter.
    Append { base: char, shape: Shape },
    /// Turn a final `d` into `đ`.
    Stroke,
    /// Shape the `uo` pair as a whole.
    HornPair,
    /// Double the last letter into a circumflex.
    Double {
        /// The vowels the rule accepts, if the file restricted them.
        bases: Option<Vec<char>>,
    },
    /// Remove the tone.
    RemoveTone,
    /// Remove every diacritic.
    RemoveAll,
}

/// The shape a rule asks for.
#[derive(Debug, Clone, Copy)]
enum ShapeChoice {
    /// Resolve the shape from the base vowel.
    Auto,
    /// `ă`.
    Breve,
    /// `ơ`, `ư`.
    Horn,
    /// `â`, `ê`, `ô`.
    Circumflex,
}

/// One rule as it was written in the file.
#[derive(Debug, Clone)]
struct SourceRule {
    key: char,
    priority: i64,
    kind: Kind,
}

/// Read a method file and turn it into a spec.
///
/// The file is checked as strictly as the schema allows: an unknown field, an
/// unknown condition or two rules that tie are errors, so a method file is
/// never half-understood.
pub fn load(text: &str) -> Result<MethodFile, Error> {
    let document =
        toml::parse(text).map_err(|error| Error::new(format!("invalid TOML: {error}")))?;
    from_document(&document)
}

/// Turn a parsed document into a method.
fn from_document(document: &BTreeMap<String, Value>) -> Result<MethodFile, Error> {
    check_keys(document, METHOD_FIELDS, "the method")?;

    let schema = match document.get("schema") {
        None => SCHEMA_VERSION,
        Some(value) => value
            .as_integer()
            .ok_or_else(|| Error::new("'schema' must be an integer"))?,
    };
    if schema != SCHEMA_VERSION {
        return Err(Error::new(format!(
            "unsupported schema version {schema}; this loader reads version {SCHEMA_VERSION}"
        )));
    }

    let id = required_string(document, "id")?;
    if !is_valid_id(&id) {
        return Err(Error::new(format!(
            "the method id {id:?} must start with a lower case letter or a digit and may only contain lower case letters, digits, '-' and '_'"
        )));
    }
    let replaces_builtin = document
        .get("override")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    if !replaces_builtin && Method::ALL.iter().any(|method| method.id() == id) {
        return Err(Error::new(format!(
            "the id {id:?} is a built-in method; set 'override = true' to replace it"
        )));
    }

    let name = optional_string(document, "name")?.unwrap_or_else(|| id.clone());
    let description = optional_string(document, "description")?;
    let language = optional_string(document, "language")?;

    let escape_char = match optional_string(document, "escape_char")? {
        None => None,
        Some(text) => match single_character(&text) {
            Some(ch) => Some(ch),
            None => {
                return Err(Error::new("'escape_char' must be exactly one character"));
            }
        },
    };

    if let Some(value) = document.get("repeat_cancels") {
        let repeat = value
            .as_boolean()
            .ok_or_else(|| Error::new("'repeat_cancels' must be a boolean"))?;
        if !repeat {
            return Err(Error::new(
                "'repeat_cancels = false' is not supported: a repeated modifier always cancels",
            ));
        }
    }

    let source_rules = match document.get("rule") {
        None => return Err(Error::new("the method has no '[[rule]]' table")),
        Some(value) => value
            .as_array()
            .ok_or_else(|| Error::new("'rule' must be an array of tables"))?,
    };
    if source_rules.is_empty() {
        return Err(Error::new("the method has no rules"));
    }

    let mut sources: Vec<SourceRule> = Vec::new();
    for (index, value) in source_rules.iter().enumerate() {
        let table = value
            .as_table()
            .ok_or_else(|| Error::new(format!("rule {} is not a table", index + 1)))?;
        sources.push(SourceRule::parse(table, index + 1)?);
    }

    // Two rules for the same key with the same priority are ambiguous: the
    // schema forbids the tie.
    for (index, rule) in sources.iter().enumerate() {
        for other in sources.iter().skip(index + 1) {
            if rule.key == other.key && rule.priority == other.priority {
                return Err(Error::new(format!(
                    "the rules for the key {:?} have the same priority {}; give them different priorities",
                    rule.key, rule.priority
                )));
            }
        }
    }

    // Higher priority first; the file order breaks a tie that the schema
    // already rejected.
    sources.sort_by_key(|rule| std::cmp::Reverse(rule.priority));

    let mut warnings: Vec<String> = Vec::new();
    let mut rules: Vec<Rule> = Vec::new();
    for source in &sources {
        source.expand(&mut rules, &mut warnings);
    }

    let mut spec = MethodSpec::new(id.clone(), rules);
    if let Some(ch) = escape_char {
        spec = spec.with_escape(ch);
    }

    Ok(MethodFile {
        id,
        name,
        description,
        language,
        spec,
        warnings,
    })
}

impl SourceRule {
    /// Read one rule.
    fn parse(table: &BTreeMap<String, Value>, position: usize) -> Result<SourceRule, Error> {
        check_keys(table, RULE_FIELDS, "a rule")?;

        let key_text = required_string(table, "key")?;
        let key = single_character(&key_text).ok_or_else(|| {
            Error::new(format!(
                "rule {position}: 'key' must be exactly one character"
            ))
        })?;

        let priority = match table.get("priority") {
            None => 0,
            Some(value) => value.as_integer().ok_or_else(|| {
                Error::new(format!("rule {position}: 'priority' must be an integer"))
            })?,
        };

        let kind_text = required_string(table, "kind")?;
        let when = match table.get("when") {
            None => BTreeMap::new(),
            Some(value) => value
                .as_table()
                .cloned()
                .ok_or_else(|| Error::new(format!("rule {position}: 'when' must be a table")))?,
        };
        let bases = conditions(&kind_text, &when, position)?;

        let kind = match kind_text.as_str() {
            "tone" => {
                let tone_text = required_string(table, "tone")?;
                let tone = parse_tone(&tone_text).ok_or_else(|| {
                    Error::new(format!(
                        "rule {position}: unknown tone {tone_text:?}; expected acute, grave, hook, tilde or dot"
                    ))
                })?;
                Kind::Tone { tone }
            }
            "shape" => {
                let shape_text = required_string(table, "shape")?;
                let choice = parse_shape(&shape_text).ok_or_else(|| {
                    Error::new(format!(
                        "rule {position}: unknown shape {shape_text:?}; expected auto, breve, horn or circumflex"
                    ))
                })?;
                if let Some(list) = &bases {
                    if list.is_empty() {
                        return Err(Error::new(format!(
                            "rule {position}: 'last_vowel_in' must name at least one vowel"
                        )));
                    }
                }
                Kind::Shape { choice, bases }
            }
            "insert" | "append" => {
                let text = required_string(table, "text")?;
                let (base, shape) = parse_letter(&text).ok_or_else(|| {
                    Error::new(format!(
                        "rule {position}: 'text' must be one Vietnamese letter, not {text:?}"
                    ))
                })?;
                if kind_text == "insert" {
                    Kind::Insert { base, shape }
                } else {
                    Kind::Append { base, shape }
                }
            }
            "stroke" => Kind::Stroke,
            "horn_pair" => Kind::HornPair,
            "double" => Kind::Double { bases },
            "remove_tone" => Kind::RemoveTone,
            "remove_all" => Kind::RemoveAll,
            other => {
                return Err(Error::new(format!(
                    "rule {position}: unknown kind {other:?}; expected tone, shape, insert, append, stroke, horn_pair, double, remove_tone or remove_all"
                )));
            }
        };

        Ok(SourceRule {
            key,
            priority,
            kind,
        })
    }

    /// Turn the rule into the rules the engine interprets.
    fn expand(&self, rules: &mut Vec<Rule>, warnings: &mut Vec<String>) {
        match &self.kind {
            Kind::Tone { tone } => {
                if is_vowel(self.key) {
                    warnings.push(format!(
                        "the tone rule for {:?} uses a vowel as its key, so the vowel never reaches the word",
                        self.key
                    ));
                }
                rules.push(Rule::Tone {
                    key: self.key,
                    tone: *tone,
                });
            }
            Kind::Stroke => rules.push(Rule::Stroke { key: self.key }),
            Kind::HornPair => rules.push(Rule::HornPair { key: self.key }),
            Kind::Double { bases } => {
                if let Some(list) = bases {
                    if !list.contains(&self.key) {
                        warnings.push(format!(
                            "the double rule for {:?} cannot fire: it doubles {:?}",
                            self.key, self.key
                        ));
                    }
                }
                rules.push(Rule::Double { key: self.key });
            }
            Kind::RemoveTone => rules.push(Rule::Untone { key: self.key }),
            Kind::RemoveAll => rules.push(Rule::Clear { key: self.key }),
            Kind::Insert { base, shape } => rules.push(Rule::Insert {
                key: self.key,
                base: *base,
                shape: *shape,
            }),
            Kind::Append { base, shape } => rules.push(Rule::Append {
                key: self.key,
                base: *base,
                shape: *shape,
            }),
            Kind::Shape { choice, bases } => {
                for (shape, list) in shape_rules(*choice, bases.as_deref()) {
                    rules.push(Rule::shape(self.key, shape, list));
                }
            }
        }
    }
}

/// The rules a shape rule expands into.
///
/// `auto` resolves the shape from the base vowel: `a` takes a breve, `o` and
/// `u` a horn and `e` a circumflex.
fn shape_rules(choice: ShapeChoice, bases: Option<&[char]>) -> Vec<(Shape, Vec<char>)> {
    let given = bases.map(<[char]>::to_vec);
    match choice {
        ShapeChoice::Auto => {
            let list = given.unwrap_or_else(|| vec!['a', 'o', 'u']);
            let mut out: Vec<(Shape, Vec<char>)> = Vec::new();
            for base in list {
                let target = match base {
                    'a' => Shape::Breve,
                    'o' | 'u' => Shape::Horn,
                    'e' => Shape::Circumflex,
                    _ => continue,
                };
                let mut found = false;
                for entry in out.iter_mut() {
                    if entry.0 == target {
                        entry.1.push(base);
                        found = true;
                        break;
                    }
                }
                if !found {
                    out.push((target, vec![base]));
                }
            }
            out
        }
        ShapeChoice::Breve => vec![(Shape::Breve, given.unwrap_or_else(|| vec!['a']))],
        ShapeChoice::Horn => vec![(Shape::Horn, given.unwrap_or_else(|| vec!['o', 'u']))],
        ShapeChoice::Circumflex => vec![(
            Shape::Circumflex,
            given.unwrap_or_else(|| vec!['a', 'e', 'o']),
        )],
    }
}

/// Check the conditions of a rule and return the vowel list, if it has one.
///
/// Only the conditions the engine can express are accepted; anything else is
/// an error, so a file is never silently interpreted differently.
fn conditions(
    kind: &str,
    when: &BTreeMap<String, Value>,
    position: usize,
) -> Result<Option<Vec<char>>, Error> {
    let mut bases = None;
    for (name, value) in when {
        match (kind, name.as_str()) {
            ("tone", "has_vowel") | ("shape", "has_vowel") | ("double", "has_vowel") => {
                require_true(value, position, name)?;
            }
            ("insert", "no_letters") => require_true(value, position, name)?,
            ("remove_tone", "tone_present") => require_true(value, position, name)?,
            ("insert", "position") => {
                let text = value.as_str().ok_or_else(|| {
                    Error::new(format!("rule {position}: 'position' must be a string"))
                })?;
                if text != "start" {
                    return Err(Error::new(format!(
                        "rule {position}: the position {text:?} is not supported; only 'start' is"
                    )));
                }
            }
            ("shape", "last_vowel_in") | ("double", "last_vowel_in") => {
                let items = value.as_array().ok_or_else(|| {
                    Error::new(format!("rule {position}: 'last_vowel_in' must be an array"))
                })?;
                let mut list: Vec<char> = Vec::new();
                for item in items {
                    let text = item.as_str().ok_or_else(|| {
                        Error::new(format!(
                            "rule {position}: 'last_vowel_in' must hold strings"
                        ))
                    })?;
                    let ch = single_character(text).ok_or_else(|| {
                        Error::new(format!(
                            "rule {position}: 'last_vowel_in' must hold single characters, not {text:?}"
                        ))
                    })?;
                    list.push(ch);
                }
                bases = Some(list);
            }
            _ => {
                return Err(Error::new(format!(
                    "rule {position}: the condition {name:?} is not supported for a {kind:?} rule"
                )));
            }
        }
    }
    Ok(bases)
}

fn require_true(value: &Value, position: usize, name: &str) -> Result<(), Error> {
    match value.as_boolean() {
        Some(true) => Ok(()),
        Some(false) => Err(Error::new(format!(
            "rule {position}: the condition {name:?} cannot be false in this version"
        ))),
        None => Err(Error::new(format!(
            "rule {position}: the condition {name:?} must be a boolean"
        ))),
    }
}

/// Reject fields the schema does not define.
fn check_keys(table: &BTreeMap<String, Value>, allowed: &[&str], what: &str) -> Result<(), Error> {
    for name in table.keys() {
        if !allowed.contains(&name.as_str()) {
            return Err(Error::new(format!("unknown {what} field {name:?}")));
        }
    }
    Ok(())
}

fn optional_string(table: &BTreeMap<String, Value>, name: &str) -> Result<Option<String>, Error> {
    match table.get(name) {
        None => Ok(None),
        Some(value) => match value.as_str() {
            Some(text) => Ok(Some(text.to_string())),
            None => Err(Error::new(format!(
                "'{name}' must be a string, not a {}",
                value.type_name()
            ))),
        },
    }
}

fn required_string(table: &BTreeMap<String, Value>, name: &str) -> Result<String, Error> {
    match optional_string(table, name)? {
        Some(text) => Ok(text),
        None => Err(Error::new(format!("'{name}' is required"))),
    }
}

/// The single character of a string, if it has exactly one.
fn single_character(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(first)
}

fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
}

fn is_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

fn parse_tone(text: &str) -> Option<Tone> {
    match text {
        "acute" => Some(Tone::Acute),
        "grave" => Some(Tone::Grave),
        "hook" => Some(Tone::Hook),
        "tilde" => Some(Tone::Tilde),
        "dot" => Some(Tone::Dot),
        _ => None,
    }
}

fn parse_shape(text: &str) -> Option<ShapeChoice> {
    match text {
        "auto" => Some(ShapeChoice::Auto),
        "breve" => Some(ShapeChoice::Breve),
        "horn" => Some(ShapeChoice::Horn),
        "circumflex" => Some(ShapeChoice::Circumflex),
        _ => None,
    }
}

/// The base letter and the shape of a Vietnamese character.
fn parse_letter(text: &str) -> Option<(char, Shape)> {
    let ch = single_character(text)?;
    if let Some((base, shape, _tone)) = decompose(ch) {
        return Some((base, shape));
    }
    if ch.is_ascii_lowercase() {
        return Some((ch, Shape::Plain));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{load, Error};
    use drakey_core::letter::Shape;
    use drakey_core::spec::Rule;
    use drakey_core::syllable::ToneStyle;
    use drakey_core::tone::Tone;
    use drakey_core::{Engine, Options};

    const TELEX_LIKE: &str = r#"
schema = 1
id = "demo"
name = "Demo method"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
priority = 100

[[rule]]
key = "j"
kind = "tone"
tone = "dot"
priority = 100

[[rule]]
key = "w"
kind = "shape"
shape = "auto"
priority = 90

[[rule]]
key = "e"
kind = "double"
priority = 80

[[rule]]
key = "w"
kind = "insert"
text = "ư"
priority = 10
"#;

    fn type_with(method: &str, keys: &str) -> String {
        let file = load(method).expect("method");
        let mut engine = Engine::from_spec(file.spec(), Options::default());
        let mut buffer = String::new();
        for ch in keys.chars() {
            match engine.key(ch) {
                drakey_core::Action::PassThrough => buffer.push(ch),
                drakey_core::Action::Replace { before, text } => {
                    let keep = buffer.chars().count().saturating_sub(before);
                    buffer = buffer.chars().take(keep).collect();
                    buffer.push_str(&text);
                }
            }
        }
        buffer
    }

    #[test]
    fn a_loaded_method_types_like_a_built_in_one() {
        assert_eq!(type_with(TELEX_LIKE, "vieejt"), "việt");
        assert_eq!(type_with(TELEX_LIKE, "as"), "á");
        assert_eq!(type_with(TELEX_LIKE, "aw"), "ă");
        assert_eq!(type_with(TELEX_LIKE, "w"), "ư");
    }

    #[test]
    fn the_rules_keep_their_order_and_shape() {
        let file = load(TELEX_LIKE).expect("method");
        assert_eq!(file.id, "demo");
        assert_eq!(file.name, "Demo method");
        assert_eq!(file.spec.rules.len(), 6);
        assert_eq!(
            file.spec.rules.first(),
            Some(&Rule::Tone {
                key: 's',
                tone: Tone::Acute
            })
        );
        // `auto` expands into one rule per shape.
        assert_eq!(
            file.spec.rules.get(2),
            Some(&Rule::shape('w', Shape::Breve, ['a']))
        );
        assert_eq!(
            file.spec.rules.get(3),
            Some(&Rule::shape('w', Shape::Horn, ['o', 'u']))
        );
    }

    #[test]
    fn a_higher_priority_rule_wins() {
        let method = r#"
schema = 1
id = "priority"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
priority = 10

[[rule]]
key = "s"
kind = "tone"
tone = "dot"
priority = 20
"#;
        // The rule with the higher priority is evaluated first.
        assert_eq!(type_with(method, "as"), "ạ");
    }

    #[test]
    fn an_unknown_field_is_an_error() {
        let error = load("schema = 1\nid = \"x\"\nnope = 1\n").expect_err("error");
        assert!(error.message.contains("unknown"), "{}", error.message);
    }

    #[test]
    fn an_unknown_condition_is_an_error() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { has_vowel = true, rime_in = ["uo"] }
"#;
        let error = load(method).expect_err("error");
        assert!(error.message.contains("rime_in"), "{}", error.message);
    }

    #[test]
    fn a_tie_between_two_rules_is_an_error() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"

[[rule]]
key = "s"
kind = "remove_all"
"#;
        let error = load(method).expect_err("error");
        assert!(error.message.contains("priority"), "{}", error.message);
    }

    #[test]
    fn a_built_in_id_needs_an_override() {
        let method = r#"
schema = 1
id = "telex"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
"#;
        let error = load(method).expect_err("error");
        assert!(error.message.contains("built-in"), "{}", error.message);
    }

    #[test]
    fn an_unsupported_schema_version_is_an_error() {
        let error = load("schema = 2\nid = \"x\"\n").expect_err("error");
        assert!(error.message.contains("schema"), "{}", error.message);
    }

    #[test]
    fn a_broken_file_reports_where_it_is_broken() {
        let error = load("id = \n").expect_err("error");
        assert!(matches!(error, Error { .. }));
        assert!(error.message.contains("line"), "{}", error.message);
    }

    #[test]
    fn an_empty_method_is_an_error() {
        let error = load("schema = 1\nid = \"x\"\n").expect_err("error");
        assert!(error.message.contains("rule"), "{}", error.message);
    }

    #[test]
    fn the_escape_character_is_part_of_the_method() {
        let method = r#"
schema = 1
id = "x"
escape_char = "\\"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
"#;
        let file = load(method).expect("method");
        assert_eq!(file.spec.escape_char, Some('\\'));
    }

    #[test]
    fn a_loaded_method_keeps_the_engine_options() {
        let file = load(TELEX_LIKE).expect("method");
        let engine = Engine::from_spec(file.spec(), Options::default());
        assert_eq!(engine.options().tone_style, ToneStyle::Old);
        let builtin = Engine::new(Options::default());
        assert_eq!(builtin.options().tone_style, ToneStyle::Old);
    }
}
