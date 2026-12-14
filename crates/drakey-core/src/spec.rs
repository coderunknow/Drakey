//! Methods as data: a rule list interpreted by one generic engine.
//!
//! `docs/planning/08-spec-methods.md` requires a method to be describable
//! without code. This module is the first half of that promise: the four
//! built-in methods are expressed as ordered rule lists, and
//! [`Engine::from_spec`](crate::Engine::from_spec) runs them. The method
//! loader in `drakey-methods` constructs the same [`MethodSpec`] from a file.
//!
//! Rule matching is **ordered, first applicable wins**: rules are tried in the
//! order they appear, a rule that cannot apply is skipped, and a key that
//! matches no rule is literal.
//!
//! A spec owns its rules, so a method can be built at run time. The built-in
//! methods are built once into a [`OnceLock`] each, so [`Method::spec`] still
//! hands out a `&'static` reference and the keystroke path never allocates.

use std::sync::OnceLock;

use crate::condition::Condition;
use crate::letter::Shape;
use crate::method::{self, Method, Outcome};
use crate::syllable::Word;
use crate::tone::Tone;

/// One method rule: a key plus what it does to the pending word.
#[derive(Debug, Clone, PartialEq, Eq)]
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
        bases: Box<[char]>,
    },
    /// Shape the rightmost vowel in `bases`, with the shape that vowel takes
    /// (`a` breve, `o` and `u` horn, `e` circumflex). One rule, so the
    /// rightmost vowel wins across bases: `aow` gives `aơ`, not `ă`.
    ShapeAuto {
        /// Key that fires the rule.
        key: char,
        /// Vowel bases the rule accepts.
        bases: Box<[char]>,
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
    /// A rule that fires only when its condition holds (`docs/planning/08-spec-methods.md` §3.2).
    When {
        /// The condition, checked on the word before the rule fires.
        condition: Condition,
        /// The rule the condition guards.
        rule: Box<Rule>,
    },
}

impl Rule {
    /// The key that fires this rule.
    #[must_use]
    pub fn key(&self) -> char {
        match self {
            Rule::Tone { key, .. }
            | Rule::Shape { key, .. }
            | Rule::ShapeAuto { key, .. }
            | Rule::HornPair { key }
            | Rule::Stroke { key }
            | Rule::Double { key }
            | Rule::Clear { key }
            | Rule::Untone { key }
            | Rule::Insert { key, .. }
            | Rule::Append { key, .. } => *key,
            Rule::When { rule, .. } => rule.key(),
        }
    }

    /// Build a rule that fires only when `condition` holds.
    #[must_use]
    pub fn when(condition: Condition, rule: Rule) -> Self {
        Rule::When {
            condition,
            rule: Box::new(rule),
        }
    }

    /// The vowel a shape rule would shape in `word`, with the shape it would give it.
    fn target_shape(&self, word: &Word) -> Option<(usize, Shape)> {
        match self {
            Rule::Shape { shape, bases, .. } => word.last_vowel_of(bases).map(|i| (i, *shape)),
            Rule::ShapeAuto { bases, .. } => {
                let index = word.last_vowel_of(bases)?;
                let base = word.letter(index)?.base;
                method::auto_shape(base).map(|shape| (index, shape))
            }
            Rule::When { rule, .. } => rule.target_shape(word),
            _ => None,
        }
    }

    /// Build a shape rule from the base vowels it accepts.
    ///
    /// The bases are owned, so a rule can be built at run time without
    /// borrowing a static array.
    #[must_use]
    pub fn shape(key: char, shape: Shape, bases: impl IntoIterator<Item = char>) -> Self {
        let bases: Box<[char]> = bases.into_iter().collect::<Vec<char>>().into_boxed_slice();
        Rule::Shape { key, shape, bases }
    }

    /// Build an `auto` shape rule: each base takes its own shape.
    #[must_use]
    pub fn shape_auto(key: char, bases: impl IntoIterator<Item = char>) -> Self {
        let bases: Box<[char]> = bases.into_iter().collect::<Vec<char>>().into_boxed_slice();
        Rule::ShapeAuto { key, bases }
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
            Rule::ShapeAuto { bases, .. } => applied(method::shape_auto(word, bases)),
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
            Rule::When { condition, rule } => {
                if condition.holds(word, rule.target_shape(word)) {
                    rule.fire(word, typed)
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodSpec {
    /// Stable identifier (`telex`, `simple-telex`, `vni`, `viqr`).
    pub id: String,
    /// Ordered rules; first applicable rule wins.
    pub rules: Vec<Rule>,
    /// The key that makes the next key literal, if the method has one.
    ///
    /// VIQR escapes with `\\`; the escape belongs to the method data, so a
    /// method loaded from a file can define its own.
    pub escape_char: Option<char>,
}

impl MethodSpec {
    /// Build a spec from an identifier and a rule list.
    #[must_use]
    pub fn new(id: impl Into<String>, rules: Vec<Rule>) -> Self {
        MethodSpec {
            id: id.into(),
            rules,
            escape_char: None,
        }
    }

    /// Set the escape character of the method.
    #[must_use]
    pub fn with_escape(mut self, escape_char: char) -> Self {
        self.escape_char = Some(escape_char);
        self
    }
}

/// Telex rule list (see `docs/planning/08-spec-methods.md` §2).
#[must_use]
pub fn telex() -> &'static MethodSpec {
    static TELEX: OnceLock<MethodSpec> = OnceLock::new();
    TELEX.get_or_init(|| {
        MethodSpec::new(
            "telex",
            vec![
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
                Rule::shape_auto('w', ['a', 'o', 'u']),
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
        )
    })
}

/// Simple Telex: no `[`/`]`, no `a`-breve from `w`, leading `w` is literal.
#[must_use]
pub fn simple_telex() -> &'static MethodSpec {
    static SIMPLE_TELEX: OnceLock<MethodSpec> = OnceLock::new();
    SIMPLE_TELEX.get_or_init(|| {
        MethodSpec::new(
            "simple-telex",
            vec![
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
                Rule::shape('w', Shape::Horn, ['o', 'u']),
                Rule::Double { key: 'a' },
                Rule::Double { key: 'e' },
                Rule::Double { key: 'o' },
                Rule::Stroke { key: 'd' },
            ],
        )
    })
}

/// VNI rule list.
#[must_use]
pub fn vni() -> &'static MethodSpec {
    static VNI: OnceLock<MethodSpec> = OnceLock::new();
    VNI.get_or_init(|| {
        MethodSpec::new(
            "vni",
            vec![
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
                Rule::shape('6', Shape::Circumflex, ['a', 'e', 'o']),
                Rule::HornPair { key: '7' },
                Rule::shape('7', Shape::Horn, ['o', 'u']),
                Rule::shape('8', Shape::Breve, ['a']),
                Rule::Stroke { key: '9' },
                Rule::Untone { key: '0' },
            ],
        )
    })
}

/// VIQR rule list.
#[must_use]
pub fn viqr() -> &'static MethodSpec {
    static VIQR: OnceLock<MethodSpec> = OnceLock::new();
    VIQR.get_or_init(|| {
        MethodSpec::new(
            "viqr",
            vec![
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
                Rule::shape('^', Shape::Circumflex, ['a', 'e', 'o']),
                Rule::HornPair { key: '+' },
                Rule::shape('+', Shape::Horn, ['o', 'u']),
                Rule::shape('(', Shape::Breve, ['a']),
                Rule::Untone { key: '0' },
                Rule::Stroke { key: 'd' },
            ],
        )
        .with_escape('\\')
    })
}

impl Method {
    /// The data description of this method.
    #[must_use]
    pub fn spec(self) -> &'static MethodSpec {
        match self {
            Method::Telex => telex(),
            Method::SimpleTelex => simple_telex(),
            Method::Vni => vni(),
            Method::Viqr => viqr(),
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
    for rule in &spec.rules {
        if rule.key() != c {
            continue;
        }
        if let Some(outcome) = rule.fire(word, ch) {
            return outcome;
        }
    }
    Outcome::Literal
}

#[cfg(test)]
mod tests {
    use super::{interpret, MethodSpec, Rule};
    use crate::letter::Shape;
    use crate::method::Outcome;
    use crate::syllable::{ToneStyle, Word};
    use crate::tone::Tone;

    #[test]
    fn an_auto_shape_takes_the_rightmost_vowel() {
        // `w` after `ao` shapes the `o`: the breve of the earlier `a` must not
        // win just because it is listed first.
        let spec = MethodSpec::new("auto", vec![Rule::shape_auto('w', ['a', 'o', 'u'])]);
        let mut word = Word::new();
        for ch in ['a', 'o'] {
            word.push(ch);
        }
        assert_eq!(interpret(&mut word, 'w', &spec), Outcome::Applied);
        assert_eq!(word.letter(0).map(|l| l.shape), Some(Shape::Plain));
        assert_eq!(word.letter(1).map(|l| l.shape), Some(Shape::Horn));
    }

    #[test]
    fn a_spec_built_at_runtime_behaves_like_a_built_in_one() {
        let spec = MethodSpec::new(
            "runtime",
            vec![
                Rule::Tone {
                    key: 's',
                    tone: Tone::Acute,
                },
                Rule::shape('w', Shape::Breve, ['a']),
            ],
        );
        let mut word = Word::new();
        assert_eq!(interpret(&mut word, 'a', &spec), Outcome::Literal);
        word.push('a');
        assert_eq!(interpret(&mut word, 's', &spec), Outcome::Applied);
        assert_eq!(word.render(ToneStyle::Old), "á");
        // The tone is undone; the caller is the one that emits the key.
        assert_eq!(interpret(&mut word, 's', &spec), Outcome::Cancelled);
        assert_eq!(word.render(ToneStyle::Old), "a");
    }

    #[test]
    fn the_specs_keep_their_identity() {
        for method in crate::method::Method::ALL {
            assert_eq!(method.spec().id, method.id());
            assert!(!method.spec().rules.is_empty());
        }
    }
}
