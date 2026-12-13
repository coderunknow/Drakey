//! Input-method rules: how a typed key maps to a transformation.
//!
//! Methods are pure functions over a [`Word`]; they never own state. That is
//! what makes them deterministic and replayable (see ADR-0006 in
//! `docs/planning/12-adrs.md`).

use crate::letter::Shape;
use crate::syllable::Word;
use crate::tone::Tone;

/// Supported input methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// Telex: `s f r x j` tones, `aa ee oo w dd`, `[`→ơ, `]`→ư.
    #[default]
    Telex,
    /// Simple Telex: no `[`/`]`, leading `w` is literal, `w` only after o/u.
    SimpleTelex,
    /// VNI: digits `1..5` tones, `6 7 8 9 0` shapes/removal.
    Vni,
    /// VIQR: punctuation tones, `^ + (` shapes, `dd`.
    Viqr,
}

impl Method {
    /// Parse a method name (case-insensitive, accepts `simple-telex`).
    #[must_use]
    pub fn parse(name: &str) -> Option<Method> {
        let normalised: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match normalised.as_str() {
            "telex" => Some(Method::Telex),
            "simpletelex" => Some(Method::SimpleTelex),
            "vni" => Some(Method::Vni),
            "viqr" => Some(Method::Viqr),
            _ => None,
        }
    }

    /// Stable identifier used in config files.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Method::Telex => "telex",
            Method::SimpleTelex => "simple-telex",
            Method::Vni => "vni",
            Method::Viqr => "viqr",
        }
    }
}

/// Result of offering a key to a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The key was consumed as a modifier/transformation.
    Applied,
    /// The key is not a modifier in this context; the caller decides whether
    /// it is a literal letter or ends the word.
    Literal,
}

/// Apply `ch` to `word` using `method`.
pub fn apply(word: &mut Word, ch: char, method: Method) -> Outcome {
    match method {
        Method::Telex => telex(word, ch, false),
        Method::SimpleTelex => telex(word, ch, true),
        Method::Vni => vni(word, ch),
        Method::Viqr => viqr(word, ch),
    }
}

pub(crate) fn set_tone(word: &mut Word, tone: Tone) -> Outcome {
    if !word.has_vowel() {
        return Outcome::Literal;
    }
    // Repeating the same tone removes it (provisional policy, see
    // docs/planning/08-spec-methods.md §5).
    if word.tone() == tone {
        word.set_tone(Tone::None);
    } else {
        word.set_tone(tone);
    }
    Outcome::Applied
}

pub(crate) fn set_shape_at(word: &mut Word, index: usize, shape: Shape) -> Outcome {
    let current = match word.letter(index) {
        Some(letter) => letter.shape,
        None => return Outcome::Literal,
    };
    let next = if current == shape {
        Shape::Plain
    } else {
        shape
    };
    match word.letter_mut(index) {
        Some(letter) => {
            letter.shape = next;
            Outcome::Applied
        }
        None => Outcome::Literal,
    }
}

/// Shape the rightmost vowel whose base is in `bases`.
pub(crate) fn shape_last(word: &mut Word, bases: &[char], shape: Shape) -> Outcome {
    match word.last_vowel_of(bases) {
        Some(index) => set_shape_at(word, index, shape),
        None => Outcome::Literal,
    }
}

/// `uo` + horn ⇒ `ươ`; this is the one case where a single key shapes two
/// letters, and it is required for very common words (`được`, `người`).
pub(crate) fn horn_pair(word: &mut Word) -> Option<Outcome> {
    let len = word.len();
    if len < 2 {
        return None;
    }
    let second = word.letter(len - 1)?;
    let first = word.letter(len - 2)?;
    if second.base != 'o' || second.shape == Shape::Circumflex {
        return None;
    }
    if first.base != 'u' || first.shape == Shape::Circumflex {
        return None;
    }
    let next = if second.shape == Shape::Horn {
        Shape::Plain
    } else {
        Shape::Horn
    };
    if let Some(letter) = word.letter_mut(len - 1) {
        letter.shape = next;
    }
    if let Some(letter) = word.letter_mut(len - 2) {
        letter.shape = next;
    }
    Some(Outcome::Applied)
}

pub(crate) fn stroke_d(word: &mut Word) -> Outcome {
    let len = word.len();
    if len == 0 {
        return Outcome::Literal;
    }
    let index = len - 1;
    match word.letter(index) {
        Some(letter) if letter.base == 'd' => set_shape_at(word, index, Shape::Stroke),
        _ => Outcome::Literal,
    }
}

pub(crate) fn remove_tone(word: &mut Word) -> Outcome {
    if word.tone() == Tone::None {
        Outcome::Literal
    } else {
        word.set_tone(Tone::None);
        Outcome::Applied
    }
}

pub(crate) fn remove_all(word: &mut Word) -> Outcome {
    if word.has_diacritics() {
        word.clear_diacritics();
        Outcome::Applied
    } else {
        Outcome::Literal
    }
}

/// `aa`/`ee`/`oo` ⇒ circumflex; repeating removes it.
pub(crate) fn double_vowel(word: &mut Word, base: char) -> Outcome {
    let len = word.len();
    if len == 0 {
        return Outcome::Literal;
    }
    let index = len - 1;
    match word.letter(index) {
        Some(letter)
            if letter.base == base && matches!(letter.shape, Shape::Plain | Shape::Circumflex) =>
        {
            set_shape_at(word, index, Shape::Circumflex)
        }
        _ => Outcome::Literal,
    }
}

fn telex(word: &mut Word, ch: char, simple: bool) -> Outcome {
    let c = ch.to_ascii_lowercase();
    match c {
        's' => set_tone(word, Tone::Acute),
        'f' => set_tone(word, Tone::Grave),
        'r' => set_tone(word, Tone::Hook),
        'x' => set_tone(word, Tone::Tilde),
        'j' => set_tone(word, Tone::Dot),
        'z' => remove_all(word),
        'w' => telex_w(word, simple),
        'a' | 'e' | 'o' => double_vowel(word, c),
        'd' => stroke_d(word),
        '[' if !simple => push_pair(word, 'o', Shape::Horn),
        ']' if !simple => push_pair(word, 'u', Shape::Horn),
        _ => Outcome::Literal,
    }
}

pub(crate) fn push_pair(word: &mut Word, base: char, shape: Shape) -> Outcome {
    if word.push_shaped(base, shape) {
        Outcome::Applied
    } else {
        Outcome::Literal
    }
}

fn telex_w(word: &mut Word, simple: bool) -> Outcome {
    // `uo` + w is `ươ` in both Telex variants; Simple Telex only differs in
    // that it does not shape `a` and has no `[`/`]` shortcuts.
    if let Some(outcome) = horn_pair(word) {
        return outcome;
    }
    let bases: &[char] = if simple {
        &['o', 'u']
    } else {
        &['a', 'o', 'u']
    };
    match word.last_vowel_of(bases) {
        Some(index) => {
            let base = word.letter(index).map(|l| l.base).unwrap_or('a');
            let shape = if base == 'a' {
                Shape::Breve
            } else {
                Shape::Horn
            };
            set_shape_at(word, index, shape)
        }
        None => {
            // A leading `w` is ư in Telex but stays literal in Simple Telex.
            if !simple && word.is_empty() && word.push_shaped('u', Shape::Horn) {
                Outcome::Applied
            } else {
                Outcome::Literal
            }
        }
    }
}

fn vni(word: &mut Word, ch: char) -> Outcome {
    match ch {
        '1' => set_tone(word, Tone::Acute),
        '2' => set_tone(word, Tone::Grave),
        '3' => set_tone(word, Tone::Hook),
        '4' => set_tone(word, Tone::Tilde),
        '5' => set_tone(word, Tone::Dot),
        '6' => shape_last(word, &['a', 'e', 'o'], Shape::Circumflex),
        '7' => match horn_pair(word) {
            Some(outcome) => outcome,
            None => shape_last(word, &['o', 'u'], Shape::Horn),
        },
        '8' => shape_last(word, &['a'], Shape::Breve),
        '9' => stroke_d(word),
        '0' => remove_tone(word),
        _ => Outcome::Literal,
    }
}

fn viqr(word: &mut Word, ch: char) -> Outcome {
    match ch {
        '\'' => set_tone(word, Tone::Acute),
        '`' => set_tone(word, Tone::Grave),
        '?' => set_tone(word, Tone::Hook),
        '~' => set_tone(word, Tone::Tilde),
        '.' => set_tone(word, Tone::Dot),
        '^' => shape_last(word, &['a', 'e', 'o'], Shape::Circumflex),
        '+' => match horn_pair(word) {
            Some(outcome) => outcome,
            None => shape_last(word, &['o', 'u'], Shape::Horn),
        },
        '(' => shape_last(word, &['a'], Shape::Breve),
        '0' => remove_tone(word),
        'd' => stroke_d(word),
        _ => Outcome::Literal,
    }
}

#[cfg(test)]
mod tests {
    use super::{apply, Method, Outcome};
    use crate::syllable::{ToneStyle, Word};

    fn feed(keys: &str, method: Method) -> Word {
        let mut word = Word::new();
        for ch in keys.chars() {
            if apply(&mut word, ch, method) == Outcome::Literal && ch.is_ascii_alphabetic() {
                word.push(ch.to_ascii_lowercase());
            }
        }
        word
    }

    fn render(keys: &str, method: Method) -> String {
        feed(keys, method).render(ToneStyle::Old)
    }

    #[test]
    fn telex_basics() {
        assert_eq!(render("vieejt", Method::Telex), "việt");
        assert_eq!(render("tieengs", Method::Telex), "tiếng");
        assert_eq!(render("ddi", Method::Telex), "đi");
        assert_eq!(render("aw", Method::Telex), "ă");
        assert_eq!(render("w", Method::Telex), "ư");
        assert_eq!(render("duowngf", Method::Telex), "dường");
        assert_eq!(render("nguowif", Method::Telex), "người");
        assert_eq!(render("hoas", Method::Telex), "hóa");
    }

    #[test]
    fn telex_z_removes_everything() {
        assert_eq!(render("vieejtz", Method::Telex), "viet");
        assert_eq!(render("dduwowngfz", Method::Telex), "duong");
    }

    #[test]
    fn simple_telex_leaves_leading_w_and_brackets_alone() {
        assert_eq!(render("w", Method::SimpleTelex), "w");
        assert_eq!(render("aw", Method::SimpleTelex), "aw");
        assert_eq!(render("uw", Method::SimpleTelex), "ư");
        assert_eq!(render("vieejt", Method::SimpleTelex), "việt");
    }

    #[test]
    fn vni_basics() {
        assert_eq!(render("vie6t5", Method::Vni), "việt");
        assert_eq!(render("d9i", Method::Vni), "đi");
        assert_eq!(render("du7o7ng2", Method::Vni), "dường");
        assert_eq!(render("a8", Method::Vni), "ă");
        assert_eq!(render("hoa2", Method::Vni), "hòa");
        assert_eq!(render("hoa20", Method::Vni), "hoa");
    }

    #[test]
    fn zero_removes_the_tone_only() {
        // VNI and VIQR: `0` strips the tone, the shape stays (`việt` → `viêt`).
        for method in [Method::Vni, Method::Viqr] {
            let mut word = feed("vieejt", Method::Telex);
            assert_eq!(word.render(ToneStyle::Old), "việt");
            assert_eq!(apply(&mut word, '0', method), Outcome::Applied);
            assert_eq!(word.render(ToneStyle::Old), "viêt");
            assert_eq!(apply(&mut word, '0', method), Outcome::Literal);
        }
    }

    #[test]
    fn viqr_basics() {
        assert_eq!(render("vie^.t", Method::Viqr), "việt");
        assert_eq!(render("ddi", Method::Viqr), "đi");
        assert_eq!(render("hoa`", Method::Viqr), "hòa");
        assert_eq!(render("a(", Method::Viqr), "ă");
        assert_eq!(render("duo+ng`", Method::Viqr), "dường");
    }

    #[test]
    fn modifiers_without_a_vowel_are_literal() {
        assert_eq!(render("bs", Method::Telex), "bs");
    }
}
