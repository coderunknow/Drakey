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
use drakey_core::{Condition, Position};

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
    Double,
    /// Remove the tone.
    RemoveTone,
    /// Remove every diacritic.
    RemoveAll,
}

/// The shape a rule asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

impl ShapeChoice {
    /// The shape a fixed choice applies. `Auto` has no single shape.
    fn shape(self) -> Shape {
        match self {
            ShapeChoice::Breve | ShapeChoice::Auto => Shape::Breve,
            ShapeChoice::Horn => Shape::Horn,
            ShapeChoice::Circumflex => Shape::Circumflex,
        }
    }

    /// The vowels a fixed choice accepts when the file does not name them.
    fn default_bases(self) -> Vec<char> {
        match self {
            ShapeChoice::Auto => vec!['a', 'o', 'u'],
            ShapeChoice::Breve => vec!['a'],
            ShapeChoice::Horn => vec!['o', 'u'],
            ShapeChoice::Circumflex => vec!['a', 'e', 'o'],
        }
    }

    /// The name the file uses for the choice, for messages.
    fn name(self) -> &'static str {
        match self {
            ShapeChoice::Auto => "auto",
            ShapeChoice::Breve => "breve",
            ShapeChoice::Horn => "horn",
            ShapeChoice::Circumflex => "circumflex",
        }
    }
}

/// One rule as it was written in the file.
#[derive(Debug, Clone)]
struct SourceRule {
    key: char,
    priority: i64,
    kind: Kind,
    condition: Option<Condition>,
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
    // The built-in parser reads some other spellings as a built-in method (`t_elex`
    // is Telex). The configuration selects the built-in for those, so a file under
    // such an id would be ignored without a word: it is refused here instead.
    if let Some(method) = Method::parse(&id) {
        if method.id() != id {
            return Err(Error::new(format!(
                "the method id {id:?} is the built-in {} under another spelling; choose another id",
                method.id()
            )));
        }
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

    // Two rules for the same key with the same priority are ambiguous when
    // neither has a condition that could tell them apart (spec §3.4). With a
    // condition the file order decides, as it does for a tie in priority.
    for (index, rule) in sources.iter().enumerate() {
        for other in sources.iter().skip(index + 1) {
            let unguarded = rule.condition.is_none() && other.condition.is_none();
            if unguarded && rule.key == other.key && rule.priority == other.priority {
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
        // The engine matches keys case-insensitively and lowercases the typed
        // key, so a rule written with an uppercase key would never fire.
        let key = single_character(&key_text)
            .map(|ch| ch.to_ascii_lowercase())
            .ok_or_else(|| {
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
        let (bases, condition) = conditions(&kind_text, &when, position)?;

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
                    // Every named vowel must take the shape: a vowel that cannot
                    // take it would reach the engine with its mark dropped.
                    for base in list {
                        let fits = match choice {
                            ShapeChoice::Auto => auto_shape(*base).is_some(),
                            fixed => takes(*base, fixed.shape()),
                        };
                        if !fits {
                            return Err(Error::new(match choice {
                                ShapeChoice::Auto => format!(
                                    "rule {position}: 'last_vowel_in' names {base:?}, which 'auto' cannot shape"
                                ),
                                fixed => format!(
                                    "rule {position}: 'last_vowel_in' names {base:?}, which does not take a {}",
                                    fixed.name()
                                ),
                            }));
                        }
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
            "double" => {
                // The key doubles its own letter, so a list that leaves the
                // key out can never fire.
                if let Some(list) = &bases {
                    if !list.contains(&key) {
                        return Err(Error::new(format!(
                            "rule {position}: 'last_vowel_in' must name the key {key:?}, which the double rule doubles"
                        )));
                    }
                }
                Kind::Double
            }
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
            condition,
        })
    }

    /// Turn the rule into the rules the engine interprets. The condition guards
    /// every rule the kind makes, so it is applied after the expansion.
    fn expand(&self, rules: &mut Vec<Rule>, warnings: &mut Vec<String>) {
        let first = rules.len();
        self.expand_kind(rules, warnings);
        if let Some(condition) = &self.condition {
            let guarded: Vec<Rule> = rules
                .drain(first..)
                .map(|rule| Rule::when(condition.clone(), rule))
                .collect();
            rules.extend(guarded);
        }
    }

    /// The rules of the kind, before any condition is applied.
    fn expand_kind(&self, rules: &mut Vec<Rule>, warnings: &mut Vec<String>) {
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
            Kind::Double => rules.push(Rule::Double { key: self.key }),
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
                let choice = *choice;
                let list = bases.clone().unwrap_or_else(|| choice.default_bases());
                match choice {
                    ShapeChoice::Auto => rules.push(Rule::shape_auto(self.key, list)),
                    fixed => rules.push(Rule::shape(self.key, fixed.shape(), list)),
                }
            }
        }
    }
}

/// The shape `auto` gives a base vowel: `a` a breve, `e` a circumflex, `o` and
/// `u` a horn. Other vowels take none, so `auto` cannot name them.
fn auto_shape(base: char) -> Option<Shape> {
    match base {
        'a' => Some(Shape::Breve),
        'e' => Some(Shape::Circumflex),
        'o' | 'u' => Some(Shape::Horn),
        _ => None,
    }
}

/// Whether the base vowel can take `shape` at all: `a` a breve or a
/// circumflex, `e` a circumflex, `o` a horn or a circumflex, `u` a horn.
fn takes(base: char, shape: Shape) -> bool {
    matches!(
        (base, shape),
        ('a', Shape::Breve | Shape::Circumflex)
            | ('e', Shape::Circumflex)
            | ('o', Shape::Horn | Shape::Circumflex)
            | ('u', Shape::Horn)
    )
}

/// The deepest nesting of `all`, `any` and `not` (`docs/planning/08-spec-methods.md` §3.4).
const MAX_CONDITION_DEPTH: usize = 4;

/// Read the `when` table of a rule.
///
/// `last_vowel_in` names the vowels a shape or double rule may take, so it is
/// returned apart. Every other field is a condition, and the conditions of a
/// table must all hold. An unknown field is an error, so a file is never read
/// differently from what it says.
fn conditions(
    kind: &str,
    when: &BTreeMap<String, Value>,
    position: usize,
) -> Result<(Option<Vec<char>>, Option<Condition>), Error> {
    let mut bases = None;
    let mut parts: Vec<Condition> = Vec::new();
    for (name, value) in when {
        if name == "last_vowel_in" {
            if !matches!(kind, "shape" | "double") {
                return Err(Error::new(format!(
                    "rule {position}: the condition \"last_vowel_in\" is not supported for a {kind:?} rule"
                )));
            }
            bases = Some(vowel_list(value, position)?);
        } else {
            parts.push(condition_of(kind, name, value, position, 1)?);
        }
    }
    let condition = if parts.len() > 1 {
        Some(Condition::All(parts.into_boxed_slice()))
    } else {
        parts.pop()
    };
    Ok((bases, condition))
}

/// The single characters of a `last_vowel_in` array.
fn vowel_list(value: &Value, position: usize) -> Result<Vec<char>, Error> {
    let items = value
        .as_array()
        .ok_or_else(|| Error::new(format!("rule {position}: 'last_vowel_in' must be an array")))?;
    items
        .iter()
        .map(|item| {
            let text = item.as_str().ok_or_else(|| {
                Error::new(format!(
                    "rule {position}: 'last_vowel_in' must hold strings"
                ))
            })?;
            single_character(text).ok_or_else(|| {
                Error::new(format!(
                    "rule {position}: 'last_vowel_in' must hold single characters, not {text:?}"
                ))
            })
        })
        .collect()
}

/// Read one condition. `depth` is the nesting of the table that holds it; the
/// rule's own table is 1.
fn condition_of(
    kind: &str,
    name: &str,
    value: &Value,
    position: usize,
    depth: usize,
) -> Result<Condition, Error> {
    match name {
        "has_vowel" => Ok(Condition::HasVowel(boolean(value, position, name)?)),
        "no_letters" => Ok(Condition::NoLetters(boolean(value, position, name)?)),
        "tone_present" => Ok(Condition::TonePresent(boolean(value, position, name)?)),
        "tone_absent" => Ok(Condition::TonePresent(!boolean(value, position, name)?)),
        "shape_absent_for" => {
            if kind != "shape" {
                return Err(Error::new(format!(
                    "rule {position}: the condition \"shape_absent_for\" is only for a shape rule"
                )));
            }
            Ok(Condition::ShapeAbsentFor(boolean(value, position, name)?))
        }
        "position" => {
            let text = value.as_str().ok_or_else(|| {
                Error::new(format!("rule {position}: 'position' must be a string"))
            })?;
            let place = match text {
                "start" => Position::Start,
                "end" => Position::End,
                "any" => Position::Any,
                other => {
                    return Err(Error::new(format!(
                        "rule {position}: unknown position {other:?}; expected start, end or any"
                    )));
                }
            };
            Ok(Condition::Position(place))
        }
        "rime_in" => {
            let mut rimes = Vec::new();
            for text in strings(value, position, name)? {
                if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_lowercase()) {
                    return Err(Error::new(format!(
                        "rule {position}: 'rime_in' holds lowercase base letters, not {text:?}"
                    )));
                }
                rimes.push(text);
            }
            Ok(Condition::RimeIn(rimes.into_boxed_slice()))
        }
        "preceded_by" => {
            let mut letters = Vec::new();
            for text in strings(value, position, name)? {
                let letter = single_character(&text)
                    .filter(char::is_ascii_lowercase)
                    .ok_or_else(|| {
                        Error::new(format!(
                            "rule {position}: 'preceded_by' holds single lowercase letters, not {text:?}"
                        ))
                    })?;
                letters.push(letter);
            }
            Ok(Condition::PrecededBy(letters.into_boxed_slice()))
        }
        "all" | "any" | "not" => {
            if depth > MAX_CONDITION_DEPTH {
                return Err(Error::new(format!(
                    "rule {position}: conditions nest deeper than {MAX_CONDITION_DEPTH}"
                )));
            }
            if name == "not" {
                let table = value
                    .as_table()
                    .ok_or_else(|| Error::new(format!("rule {position}: 'not' must be a table")))?;
                let inner = table_condition(kind, table, position, depth + 1)?;
                return Ok(Condition::Not(Box::new(inner)));
            }
            let items = value.as_array().ok_or_else(|| {
                Error::new(format!(
                    "rule {position}: {name:?} must be an array of tables"
                ))
            })?;
            let mut list = Vec::new();
            for item in items {
                let table = item.as_table().ok_or_else(|| {
                    Error::new(format!("rule {position}: {name:?} must hold tables"))
                })?;
                list.push(table_condition(kind, table, position, depth + 1)?);
            }
            let list = list.into_boxed_slice();
            Ok(if name == "all" {
                Condition::All(list)
            } else {
                Condition::Any(list)
            })
        }
        other => Err(Error::new(format!(
            "rule {position}: unknown condition {other:?}"
        ))),
    }
}

/// Read the table inside `all`, `any` or `not`: all of its conditions must hold.
fn table_condition(
    kind: &str,
    table: &BTreeMap<String, Value>,
    position: usize,
    depth: usize,
) -> Result<Condition, Error> {
    let mut parts: Vec<Condition> = Vec::new();
    for (name, value) in table {
        if name == "last_vowel_in" {
            return Err(Error::new(format!(
                "rule {position}: 'last_vowel_in' cannot appear inside all, any or not"
            )));
        }
        parts.push(condition_of(kind, name, value, position, depth)?);
    }
    match parts.len() {
        0 => Err(Error::new(format!(
            "rule {position}: a table inside all, any or not is empty"
        ))),
        1 => Ok(parts.swap_remove(0)),
        _ => Ok(Condition::All(parts.into_boxed_slice())),
    }
}

/// The strings of an array condition value.
fn strings(value: &Value, position: usize, name: &str) -> Result<Vec<String>, Error> {
    let items = value
        .as_array()
        .ok_or_else(|| Error::new(format!("rule {position}: {name:?} must be an array")))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| Error::new(format!("rule {position}: {name:?} must hold strings")))
        })
        .collect()
}

/// The value of a boolean condition.
fn boolean(value: &Value, position: usize, name: &str) -> Result<bool, Error> {
    value.as_boolean().ok_or_else(|| {
        Error::new(format!(
            "rule {position}: the condition {name:?} must be a boolean"
        ))
    })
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

/// Whether `id` is a valid method id: a lowercase letter or digit, then
/// lowercase letters, digits, `-` and `_`. The configuration uses the same rule.
#[must_use]
pub fn is_valid_method_id(id: &str) -> bool {
    is_valid_id(id)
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
        // One rule per `[[rule]]` table: `auto` is a single rule now.
        assert_eq!(file.spec.rules.len(), 5);
        assert_eq!(
            file.spec.rules.first(),
            Some(&Rule::Tone {
                key: 's',
                tone: Tone::Acute
            })
        );
        // `auto` is one rule: the rightmost vowel decides the shape.
        assert_eq!(
            file.spec.rules.get(2),
            Some(&Rule::shape_auto('w', ['a', 'o', 'u']))
        );
    }

    #[test]
    fn an_uppercase_key_fires_like_its_lowercase() {
        let method = r#"
schema = 1
id = "upper"

[[rule]]
key = "S"
kind = "tone"
tone = "acute"
"#;
        assert_eq!(type_with(method, "as"), "á");
    }

    #[test]
    fn auto_shapes_the_rightmost_vowel_whatever_its_base() {
        // The breve must not win just because `a` is listed first.
        let method = r#"
schema = 1
id = "auto"

[[rule]]
key = "w"
kind = "shape"
shape = "auto"
"#;
        assert_eq!(type_with(method, "aow"), "aơ");
        // `auw` shapes the `u`, the rightmost vowel; the `a` stays plain.
        assert_eq!(type_with(method, "auw"), "aư");
        assert_eq!(type_with(method, "aw"), "ă");
    }

    #[test]
    fn a_double_rule_that_cannot_fire_is_rejected() {
        let method = r#"
schema = 1
id = "impossible"

[[rule]]
key = "a"
kind = "double"
when = { last_vowel_in = ["o"] }
"#;
        let error = load(method).expect_err("the rule can never fire");
        assert!(error.to_string().contains("must name the key"), "{error}");
    }

    #[test]
    fn a_fixed_shape_needs_a_vowel_that_takes_it() {
        let method = r#"
schema = 1
id = "horn-on-a"

[[rule]]
key = "w"
kind = "shape"
shape = "horn"
when = { last_vowel_in = ["a"] }
"#;
        let error = load(method).expect_err("horn cannot apply to a");
        assert!(
            error.to_string().contains("does not take a horn"),
            "{error}"
        );
    }

    #[test]
    fn a_fixed_shape_is_checked_for_every_named_vowel() {
        // `i` takes no horn, so naming it beside `o` is an error, not a
        // silently dropped mark.
        let method = r#"
schema = 1
id = "horn-on-i"

[[rule]]
key = "w"
kind = "shape"
shape = "horn"
when = { last_vowel_in = ["o", "i"] }
"#;
        let error = load(method).expect_err("horn cannot apply to i");
        assert!(error.to_string().contains("names 'i'"), "{error}");
    }

    #[test]
    fn circumflex_on_a_loads_because_a_takes_it() {
        let method = r#"
schema = 1
id = "circumflex-on-a"

[[rule]]
key = "a"
kind = "shape"
shape = "circumflex"
when = { last_vowel_in = ["a"] }
"#;
        assert!(load(method).is_ok(), "a takes a circumflex");
    }

    #[test]
    fn auto_cannot_name_a_vowel_it_cannot_shape() {
        let method = r#"
schema = 1
id = "auto-on-i"

[[rule]]
key = "w"
kind = "shape"
shape = "auto"
when = { last_vowel_in = ["a", "i"] }
"#;
        let error = load(method).expect_err("auto has no shape for i");
        assert!(error.to_string().contains("'auto' cannot shape"), "{error}");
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
when = { has_vowel = true, frobnicate = ["uo"] }
"#;
        let error = load(method).expect_err("error");
        assert!(error.message.contains("frobnicate"), "{}", error.message);
    }

    #[test]
    fn a_condition_must_hold_for_the_rule_to_fire() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "z"
kind = "tone"
tone = "acute"
when = { position = "end" }
"#;
        assert_eq!(type_with(method, "z"), "z");
        assert_eq!(type_with(method, "az"), "á");
    }

    #[test]
    fn conditions_compose_with_all_and_not() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { all = [ { has_vowel = true }, { not = { tone_present = true } } ] }
"#;
        assert_eq!(type_with(method, "s"), "s");
        assert_eq!(type_with(method, "as"), "á");
    }

    #[test]
    fn a_rime_condition_reads_the_base_letters() {
        let method = |rime: &str| {
            format!(
                "schema = 1\nid = \"x\"\n\n[[rule]]\nkey = \"s\"\nkind = \"tone\"\ntone = \"acute\"\nwhen = {{ rime_in = [\"{rime}\"] }}\n"
            )
        };
        assert_eq!(type_with(&method("an"), "bans"), "bán");
        assert_eq!(type_with(&method("an"), "bas"), "bas");
    }

    #[test]
    fn four_nested_combinators_load_and_five_are_refused() {
        let four = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { all = [ { all = [ { any = [ { not = { has_vowel = true } } ] } ] } ] }
"#;
        assert!(load(four).is_ok());
        let five = four.replace(
            "{ not = { has_vowel = true } }",
            "{ all = [ { not = { has_vowel = true } } ] }",
        );
        let error = load(&five).expect_err("error");
        assert!(error.message.contains("deeper than 4"), "{}", error.message);
    }

    #[test]
    fn shape_absent_for_is_only_for_a_shape_rule() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { shape_absent_for = true }
"#;
        let error = load(method).expect_err("error");
        assert!(
            error.message.contains("shape_absent_for"),
            "{}",
            error.message
        );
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
    fn a_tie_with_a_condition_is_resolved_by_file_order() {
        let method = r#"
schema = 1
id = "x"

[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { has_vowel = true }

[[rule]]
key = "s"
kind = "tone"
tone = "grave"
"#;
        assert_eq!(type_with(method, "as"), "á");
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
    fn an_id_that_spells_a_built_in_method_another_way_is_refused() {
        let rule = "\n[[rule]]\nkey = \"s\"\nkind = \"tone\"\ntone = \"acute\"\n";
        let refused = format!("schema = 1\nid = \"t_elex\"\n{rule}");
        let error = load(&refused).expect_err("error");
        assert!(error.message.contains("built-in"), "{}", error.message);
        let accepted = format!("schema = 1\nid = \"my-telex\"\n{rule}");
        assert!(load(&accepted).is_ok());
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
