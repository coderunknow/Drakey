//! Methods as data: a rule list interpreted by one generic engine.
//!
//! `docs/planning/08-spec-methods.md` requires a method to be describable
//! without code. This module is the first half of that promise: the four
//! built-in methods are expressed as ordered rule lists, and
//! [`Engine::from_spec`](crate::Engine::from_spec) runs them. The TOML loader
//! (T-104a) will construct the same [`MethodSpec`] from a file.
//!
//! Rule matching is **ordered, first applicable wins**: rules are tried in the
//! order they appear, a rule that cannot apply is skipped, and a key that
//! matches no rule is literal.

use crate::letter::Shape;
use crate::method::{self, Method, Outcome};
use crate::syllable::Word;
use crate::tone::Tone;

/// One method rule: a key plus what it does to the pending word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Toggle a tone (`s`, `1`, `'`).
    Tone {
        /// Key that fires the rule.
        key: char,
        /// Tone it applies.
        tone: Tone,
    },
    /// Shape the rightmost vowel whose base is listed.
    Shape {
        /// Key that fires the rule.
        key: char,
        /// Shape it applies.
        shape: Shape,
        /// Vowel bases the rule accepts.
        bases: &'static [char],
    },
    /// Shape the `uo` pair as a whole (`ươ`), then fall through.
    HornPair {
        /// Key that fires the rule.
        key: char,
    },
    /// Turn a final `d` into `đ`.
    Stroke {
        /// Key that fires the rule.
        key: char,
    },
    /// Double the last vowel into a circumflex (`aa`, `ee`, `oo`).
    Double {
        /// Key that fires the rule.
        key: char,
    },
    /// Remove every diacritic (`z`).
    Clear {
        /// Key that fires the rule.
        key: char,
    },
    /// Remove the tone only (`0`).
    Untone {
        /// Key that fires the rule.
        key: char,
    },
    /// Insert a shaped letter when the word is empty (`w` → `ư`).
    Insert {
        /// Key that fires the rule.
        key: char,
        /// Letter base to insert.
        base: char,
        /// Shape of the inserted letter.
        shape: Shape,
    },
    /// Append a shaped letter (`[` → `ơ`, `]` → `ư`).
    Append {
        /// Key that fires the rule.
        key: char,
        /// Letter base to append.
        base: char,
        /// Shape of the appended letter.
        shape: Shape,
    },
}

impl Rule {
    /// The key that fires this rule.
    #[must_use]
    pub const fn key(&self) -> char {
        match self {
            Rule::Tone { key, .. }
            | Rule::Shape { key, .. }
            | Rule::HornPair { key }
            | Rule::Stroke { key }
            | Rule::Double { key }
            | Rule::Clear { key }
            | Rule::Untone { key }
            | Rule::Insert { key, .. }
            | Rule::Append { key, .. } => *key,
        }
    }

    /// Try the rule; `None` means "not applicable, try the next one".
    ///
    /// `typed` is the key as the user typed it. Rule matching is
    /// case-insensitive, but the stroke rule needs the case: it creates a new
    /// letter, so `d` `D` is `Đ`.
    fn fire(&self, word: &mut Word, typed: char) -> Option<Outcome> {
        let applied = |outcome: Outcome| match outcome {
            Outcome::Applied => Some(Outcome::Applied),
            Outcome::Cancelled => Some(Outcome::Cancelled),
            Outcome::Literal => None,
        };
        match self {
            Rule::Tone { tone, .. } => applied(method::set_tone(word, *tone)),
            Rule::Shape { shape, bases, .. } => applied(method::shape_last(word, bases, *shape)),
            Rule::HornPair { .. } => method::horn_pair(word),
            Rule::Stroke { .. } => applied(method::stroke_d(word, typed.is_ascii_uppercase())),
            Rule::Double { .. } => {
                // The key doubles its own letter: `a` only doubles an `a`.
                applied(method::double_vowel(word, self.key()))
            }
            Rule::Clear { .. } => applied(method::remove_all(word)),
            Rule::Untone { .. } => applied(method::remove_tone(word)),
            Rule::Insert { base, shape, .. } => {
                if word.is_empty() && word.push_shaped(*base, *shape) {
                    Some(Outcome::Applied)
                } else {
                    None
                }
            }
            Rule::Append { base, shape, .. } => {
                if word.push_shaped(*base, *shape) {
                    Some(Outcome::Applied)
                } else {
                    None
                }
            }
        }
    }
}

/// A method expressed as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodSpec {
    /// Stable identifier (`telex`, `simple-telex`, `vni`, `viqr`).
    pub id: &'static str,
    /// Ordered rules; first applicable rule wins.
    pub rules: &'static [Rule],
}

/// Telex rule list (see `docs/planning/08-spec-methods.md` §2).
pub const TELEX: MethodSpec = MethodSpec {
    id: "telex",
    rules: &[
        Rule::Tone {
            key: 's',
            tone: Tone::Acute,
        },
        Rule::Tone {
            key: 'f',
            tone: Tone::Grave,
        },
        Rule::Tone {
            key: 'r',
            tone: Tone::Hook,
        },
        Rule::Tone {
            key: 'x',
            tone: Tone::Tilde,
        },
        Rule::Tone {
            key: 'j',
            tone: Tone::Dot,
        },
        Rule::Clear { key: 'z' },
        Rule::HornPair { key: 'w' },
        Rule::Shape {
            key: 'w',
            shape: Shape::Breve,
            bases: &['a'],
        },
        Rule::Shape {
            key: 'w',
            shape: Shape::Horn,
            bases: &['o', 'u'],
        },
        Rule::Insert {
            key: 'w',
            base: 'u',
            shape: Shape::Horn,
        },
        Rule::Double { key: 'a' },
        Rule::Double { key: 'e' },
        Rule::Double { key: 'o' },
        Rule::Stroke { key: 'd' },
        Rule::Append {
            key: '[',
            base: 'o',
            shape: Shape::Horn,
        },
        Rule::Append {
            key: ']',
            base: 'u',
            shape: Shape::Horn,
        },
    ],
};

/// Simple Telex: no `[`/`]`, no `a`-breve from `w`, leading `w` is literal.
pub const SIMPLE_TELEX: MethodSpec = MethodSpec {
    id: "simple-telex",
    rules: &[
        Rule::Tone {
            key: 's',
            tone: Tone::Acute,
        },
        Rule::Tone {
            key: 'f',
            tone: Tone::Grave,
        },
        Rule::Tone {
            key: 'r',
            tone: Tone::Hook,
        },
        Rule::Tone {
            key: 'x',
            tone: Tone::Tilde,
        },
        Rule::Tone {
            key: 'j',
            tone: Tone::Dot,
        },
        Rule::Clear { key: 'z' },
        Rule::HornPair { key: 'w' },
        Rule::Shape {
            key: 'w',
            shape: Shape::Horn,
            bases: &['o', 'u'],
        },
        Rule::Double { key: 'a' },
        Rule::Double { key: 'e' },
        Rule::Double { key: 'o' },
        Rule::Stroke { key: 'd' },
    ],
};

/// VNI rule list.
pub const VNI: MethodSpec = MethodSpec {
    id: "vni",
    rules: &[
        Rule::Tone {
            key: '1',
            tone: Tone::Acute,
        },
        Rule::Tone {
            key: '2',
            tone: Tone::Grave,
        },
        Rule::Tone {
            key: '3',
            tone: Tone::Hook,
        },
        Rule::Tone {
            key: '4',
            tone: Tone::Tilde,
        },
        Rule::Tone {
            key: '5',
            tone: Tone::Dot,
        },
        Rule::Shape {
            key: '6',
            shape: Shape::Circumflex,
            bases: &['a', 'e', 'o'],
        },
        Rule::HornPair { key: '7' },
        Rule::Shape {
            key: '7',
            shape: Shape::Horn,
            bases: &['o', 'u'],
        },
        Rule::Shape {
            key: '8',
            shape: Shape::Breve,
            bases: &['a'],
        },
        Rule::Stroke { key: '9' },
        Rule::Untone { key: '0' },
    ],
};

/// VIQR rule list.
pub const VIQR: MethodSpec = MethodSpec {
    id: "viqr",
    rules: &[
        Rule::Tone {
            key: '\'',
            tone: Tone::Acute,
        },
        Rule::Tone {
            key: '`',
            tone: Tone::Grave,
        },
        Rule::Tone {
            key: '?',
            tone: Tone::Hook,
        },
        Rule::Tone {
            key: '~',
            tone: Tone::Tilde,
        },
        Rule::Tone {
            key: '.',
            tone: Tone::Dot,
        },
        Rule::Shape {
            key: '^',
            shape: Shape::Circumflex,
            bases: &['a', 'e', 'o'],
        },
        Rule::HornPair { key: '+' },
        Rule::Shape {
            key: '+',
            shape: Shape::Horn,
            bases: &['o', 'u'],
        },
        Rule::Shape {
            key: '(',
            shape: Shape::Breve,
            bases: &['a'],
        },
        Rule::Untone { key: '0' },
        Rule::Stroke { key: 'd' },
    ],
};

impl Method {
    /// The data description of this method.
    #[must_use]
    pub const fn spec(self) -> &'static MethodSpec {
        match self {
            Method::Telex => &TELEX,
            Method::SimpleTelex => &SIMPLE_TELEX,
            Method::Vni => &VNI,
            Method::Viqr => &VIQR,
        }
    }
}

/// Apply `ch` to `word` by interpreting `spec`.
///
/// `ch` is the character as the user typed it: rule keys are matched
/// case-insensitively, but the stroke rule follows the case of the key that
/// created the letter.
pub fn interpret(word: &mut Word, ch: char, spec: &MethodSpec) -> Outcome {
    let c = ch.to_ascii_lowercase();
    for rule in spec.rules {
        if rule.key() != c {
            continue;
        }
        if let Some(outcome) = rule.fire(word, ch) {
            return outcome;
        }
    }
    Outcome::Literal
}
