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
    /// Every supported method, in a stable order.
    ///
    /// The order is the order the methods are listed in the documentation and
    /// in `drakey methods`, so any listing is reproducible.
    pub const ALL: [Method; 4] = [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ];

    /// Parse a built-in method id: one of [`Method::ALL`]'s ids, in any case.
    ///
    /// No other spelling is a built-in. A name such as `t_elex` is not Telex:
    /// it may name a method file, and the configuration reads it as an id.
    #[must_use]
    pub fn parse(name: &str) -> Option<Method> {
        Method::ALL
            .iter()
            .copied()
            .find(|method| method.id().eq_ignore_ascii_case(name))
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
    /// The key cancelled a modifier that was already applied.
    ///
    /// The modifier's effect is undone and the key is *also* emitted literally,
    /// which is the repeat-to-cancel rule of `docs/planning/07-spec-engine.md`
    /// §7.2: `as` `s` gives `as`, `aw` `w` gives `aw`, `dd` `d` gives `dd`.
    Cancelled,
}

/// Apply `ch` to `word` using `method`.
///
/// Every method is a rule list (see [`crate::spec`]); this is the single
/// interpreter, so a method cannot behave differently from its data.
///
/// `ch` is the character as the user typed it. Matching is case-insensitive,
/// but the stroke rule needs the case: `d` `D` is `Đ`.
pub fn apply(word: &mut Word, ch: char, method: Method) -> Outcome {
    crate::spec::interpret(word, ch, method.spec())
}

pub(crate) fn set_tone(word: &mut Word, tone: Tone) -> Outcome {
    if !word.has_vowel() {
        return Outcome::Literal;
    }
    // Repeating the same tone removes it (repeat-to-cancel, see
    // docs/planning/07-spec-engine.md §7.2).
    if word.tone() == tone {
        word.set_tone(Tone::None);
        Outcome::Cancelled
    } else {
        word.set_tone(tone);
        Outcome::Applied
    }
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
            if current == shape {
                Outcome::Cancelled
            } else {
                Outcome::Applied
            }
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

/// Shape the rightmost vowel in `bases` with the shape its base takes.
///
/// The vowel is chosen first, so a later vowel is never passed over for an
/// earlier one that happens to take the same rule.
pub(crate) fn shape_auto(word: &mut Word, bases: &[char]) -> Outcome {
    let Some(index) = word.last_vowel_of(bases) else {
        return Outcome::Literal;
    };
    let Some(base) = word.letter(index).map(|letter| letter.base) else {
        return Outcome::Literal;
    };
    // Only the vowels `auto_shape` names take a shape; any other base is literal.
    let Some(shape) = auto_shape(base) else {
        return Outcome::Literal;
    };
    set_shape_at(word, index, shape)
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
    let cancelled = next == Shape::Plain;
    if let Some(letter) = word.letter_mut(len - 1) {
        letter.shape = next;
    }
    if let Some(letter) = word.letter_mut(len - 2) {
        letter.shape = next;
    }
    Some(if cancelled {
        Outcome::Cancelled
    } else {
        Outcome::Applied
    })
}

/// Turn a final `d` into `đ`.
///
/// `upper` is the case of the key that triggered the rule: the stroke creates
/// a *new* letter, so `d` `D` is `Đ` while `D` `d` is `Đ` too.
pub(crate) fn stroke_d(word: &mut Word, upper: bool) -> Outcome {
    let len = word.len();
    if len == 0 {
        return Outcome::Literal;
    }
    let index = len - 1;
    let is_d = word.letter(index).map(|l| l.base == 'd').unwrap_or(false);
    if !is_d {
        return Outcome::Literal;
    }
    let outcome = set_shape_at(word, index, Shape::Stroke);
    if outcome == Outcome::Applied && upper {
        if let Some(letter) = word.letter_mut(index) {
            letter.upper = true;
        }
    }
    outcome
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

/// The shape a base vowel takes under `auto`: `a` a breve, `e` a circumflex,
/// `o` and `u` a horn. Shared by the built-in `auto` and the spec rule, so the
/// two cannot disagree.
pub(crate) fn auto_shape(base: char) -> Option<Shape> {
    match base {
        'a' => Some(Shape::Breve),
        'e' => Some(Shape::Circumflex),
        'o' | 'u' => Some(Shape::Horn),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{apply, Method, Outcome};
    use crate::syllable::{ToneStyle, Word};

    #[test]
    fn only_the_built_in_ids_are_built_in() {
        assert_eq!(Method::parse("Telex"), Some(Method::Telex));
        assert_eq!(Method::parse("simple-telex"), Some(Method::SimpleTelex));
        assert_eq!(Method::parse("VIQR"), Some(Method::Viqr));
        assert_eq!(Method::parse("t_elex"), None);
        assert_eq!(Method::parse("simpletelex"), None);
        assert_eq!(Method::parse("simple telex"), None);
    }

    fn feed(keys: &str, method: Method) -> Word {
        let mut word = Word::new();
        for ch in keys.chars() {
            // A cancelled modifier is undone *and* emitted literally, so both
            // `Literal` and `Cancelled` leave the key in the word.
            if apply(&mut word, ch, method) != Outcome::Applied && ch.is_ascii_alphabetic() {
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

    /// Offer one key the way the engine does: a key that is not consumed as a
    /// modifier becomes part of the word, whether it was literal or cancelled
    /// a modifier.
    fn feed_one(word: &mut Word, ch: char, method: Method) -> Outcome {
        let outcome = apply(word, ch, method);
        if outcome != Outcome::Applied {
            word.push(ch.to_ascii_lowercase());
        }
        outcome
    }

    #[test]
    fn repeating_a_tone_cancels_it() {
        let mut word = Word::new();
        assert_eq!(feed_one(&mut word, 'a', Method::Telex), Outcome::Literal);
        assert_eq!(feed_one(&mut word, 's', Method::Telex), Outcome::Applied);
        assert_eq!(word.render(ToneStyle::Old), "á");
        // The second `s` undoes the tone *and* is emitted literally.
        assert_eq!(feed_one(&mut word, 's', Method::Telex), Outcome::Cancelled);
        assert_eq!(word.render(ToneStyle::Old), "as");
    }

    #[test]
    fn repeating_a_shape_cancels_it() {
        let mut word = Word::new();
        assert_eq!(feed_one(&mut word, 'a', Method::Telex), Outcome::Literal);
        assert_eq!(feed_one(&mut word, 'w', Method::Telex), Outcome::Applied);
        assert_eq!(word.render(ToneStyle::Old), "ă");
        assert_eq!(feed_one(&mut word, 'w', Method::Telex), Outcome::Cancelled);
        assert_eq!(word.render(ToneStyle::Old), "aw");
    }

    #[test]
    fn repeating_the_stroke_cancels_it() {
        let mut word = Word::new();
        assert_eq!(feed_one(&mut word, 'd', Method::Telex), Outcome::Literal);
        assert_eq!(feed_one(&mut word, 'd', Method::Telex), Outcome::Applied);
        assert_eq!(word.render(ToneStyle::Old), "đ");
        assert_eq!(feed_one(&mut word, 'd', Method::Telex), Outcome::Cancelled);
        assert_eq!(word.render(ToneStyle::Old), "dd");
    }
}
