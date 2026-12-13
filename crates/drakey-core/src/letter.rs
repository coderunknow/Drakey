//! Letter model: a base letter plus one diacritic shape and its case.
//!
//! Vietnamese needs at most one shape per letter (ă â ê ô ơ ư đ) and one tone
//! per syllable, so a letter is `(base, shape, case)` and the tone lives on the
//! [`crate::syllable::Word`].
//!
//! The case lives on the letter, not on the word: the user typed `V` and `iệt`
//! separately, so the word must render `Việt`. Modifiers never change the case
//! of the letter they modify — with one exception, the stroke rule, which
//! *creates* a new letter (`d` → `đ`) and therefore follows the case of the key
//! that created it.

use crate::tone::Tone;

/// Diacritic shape applied to a base letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Shape {
    #[default]
    Plain,
    /// ă (breve).
    Breve,
    /// â ê ô (circumflex).
    Circumflex,
    /// ơ ư (horn).
    Horn,
    /// đ (stroke).
    Stroke,
}

impl Shape {
    /// True for any shape other than [`Shape::Plain`].
    #[must_use]
    pub const fn is_modified(self) -> bool {
        !matches!(self, Shape::Plain)
    }
}

/// A base letter with an optional shape and the case it was typed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Letter {
    /// Lowercase base letter (`a`..`z`); consonants outside the Vietnamese
    /// repertoire may hold any ASCII lowercase character.
    pub base: char,
    /// Diacritic shape.
    pub shape: Shape,
    /// True when the user typed this letter in uppercase.
    pub upper: bool,
}

impl Letter {
    /// A plain lowercase letter.
    #[must_use]
    pub const fn plain(base: char) -> Self {
        Letter {
            base,
            shape: Shape::Plain,
            upper: false,
        }
    }

    /// A shaped letter, if the combination exists in Vietnamese.
    #[must_use]
    pub fn shaped(base: char, shape: Shape) -> Option<Self> {
        Letter::with_case(base, shape, false)
    }

    /// A shaped letter with an explicit case, if the combination exists.
    #[must_use]
    pub fn with_case(base: char, shape: Shape, upper: bool) -> Option<Self> {
        let letter = Letter { base, shape, upper };
        compose(letter, Tone::None).map(|_| letter)
    }

    /// True when this letter is a vowel.
    #[must_use]
    pub fn is_vowel(&self) -> bool {
        is_vowel_base(self.base)
    }
}

/// True for the six vowel base letters.
#[must_use]
pub const fn is_vowel_base(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

/// True for `a`..`z` and `A`..`Z`.
#[must_use]
pub const fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

/// The twelve vowel rows: `(base, shape, [none, acute, grave, hook, tilde, dot])`.
///
/// This table is the single source of truth for vowel composition; every
/// Vietnamese vowel character appears exactly once.
static VOWEL_ROWS: [(char, Shape, [char; Tone::COUNT]); 12] = [
    ('a', Shape::Plain, ['a', 'á', 'à', 'ả', 'ã', 'ạ']),
    ('a', Shape::Breve, ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('a', Shape::Circumflex, ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', Shape::Plain, ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('e', Shape::Circumflex, ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', Shape::Plain, ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', Shape::Plain, ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('o', Shape::Circumflex, ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('o', Shape::Horn, ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', Shape::Plain, ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('u', Shape::Horn, ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', Shape::Plain, ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

/// The composition row of a `(base, shape)` pair, if Vietnamese has that vowel.
fn vowel_row(base: char, shape: Shape) -> Option<&'static [char; Tone::COUNT]> {
    // A direct lookup instead of a scan: `compose` runs once per letter per
    // render, so it sits on the hot path of every keystroke.
    let row = match (base, shape) {
        ('a', Shape::Plain) => &VOWEL_ROWS[0].2,
        ('a', Shape::Breve) => &VOWEL_ROWS[1].2,
        ('a', Shape::Circumflex) => &VOWEL_ROWS[2].2,
        ('e', Shape::Plain) => &VOWEL_ROWS[3].2,
        ('e', Shape::Circumflex) => &VOWEL_ROWS[4].2,
        ('i', Shape::Plain) => &VOWEL_ROWS[5].2,
        ('o', Shape::Plain) => &VOWEL_ROWS[6].2,
        ('o', Shape::Circumflex) => &VOWEL_ROWS[7].2,
        ('o', Shape::Horn) => &VOWEL_ROWS[8].2,
        ('u', Shape::Plain) => &VOWEL_ROWS[9].2,
        ('u', Shape::Horn) => &VOWEL_ROWS[10].2,
        ('y', Shape::Plain) => &VOWEL_ROWS[11].2,
        _ => return None,
    };
    Some(row)
}

/// Compose a letter and a tone into a single precomposed character.
///
/// Returns `None` for combinations Vietnamese does not use, e.g. `đ` with a
/// tone or an unknown base/shape pair.
#[must_use]
pub fn compose(letter: Letter, tone: Tone) -> Option<char> {
    if letter.base == 'd' && letter.shape == Shape::Stroke {
        return match tone {
            Tone::None => Some('đ'),
            _ => None,
        };
    }
    vowel_row(letter.base, letter.shape)
        .and_then(|row| row.get(tone.index()))
        .copied()
}

/// Split a precomposed Vietnamese character back into `(base, shape, tone)`.
///
/// Returns `None` for characters outside the Vietnamese repertoire.
#[must_use]
pub fn decompose(c: char) -> Option<(char, Shape, Tone)> {
    if c == 'đ' {
        return Some(('d', Shape::Stroke, Tone::None));
    }
    for (base, shape, row) in VOWEL_ROWS.iter() {
        for (i, ch) in row.iter().enumerate() {
            if *ch == c {
                let tone = match i {
                    0 => Tone::None,
                    1 => Tone::Acute,
                    2 => Tone::Grave,
                    3 => Tone::Hook,
                    4 => Tone::Tilde,
                    _ => Tone::Dot,
                };
                return Some((*base, *shape, tone));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{compose, decompose, is_vowel_base, Letter, Shape};
    use crate::tone::Tone;

    #[test]
    fn composes_every_vowel_row() {
        let rows: [(char, Shape, char); 12] = [
            ('a', Shape::Plain, 'a'),
            ('a', Shape::Breve, 'ă'),
            ('a', Shape::Circumflex, 'â'),
            ('e', Shape::Plain, 'e'),
            ('e', Shape::Circumflex, 'ê'),
            ('i', Shape::Plain, 'i'),
            ('o', Shape::Plain, 'o'),
            ('o', Shape::Circumflex, 'ô'),
            ('o', Shape::Horn, 'ơ'),
            ('u', Shape::Plain, 'u'),
            ('u', Shape::Horn, 'ư'),
            ('y', Shape::Plain, 'y'),
        ];
        for (base, shape, expected) in rows {
            let letter = Letter::with_case(base, shape, false).expect("valid Vietnamese vowel");
            assert_eq!(compose(letter, Tone::None), Some(expected));
        }
    }

    #[test]
    fn round_trips_all_vietnamese_characters() {
        let mut seen = 0usize;
        for (base, shape, row) in super::VOWEL_ROWS.iter() {
            for (i, ch) in row.iter().enumerate() {
                let tone = match i {
                    0 => Tone::None,
                    1 => Tone::Acute,
                    2 => Tone::Grave,
                    3 => Tone::Hook,
                    4 => Tone::Tilde,
                    _ => Tone::Dot,
                };
                assert_eq!(decompose(*ch), Some((*base, *shape, tone)), "char {ch}");
                let letter = Letter {
                    base: *base,
                    shape: *shape,
                    upper: false,
                };
                assert_eq!(compose(letter, tone), Some(*ch));
                seen += 1;
            }
        }
        assert_eq!(seen, 12 * Tone::COUNT);
        assert_eq!(decompose('đ'), Some(('d', Shape::Stroke, Tone::None)));
        assert_eq!(compose(Letter::plain('d'), Tone::Acute), None);
        assert_eq!(decompose('z'), None);
    }

    #[test]
    fn vowel_bases_are_exact() {
        for c in 'a'..='z' {
            assert_eq!(
                is_vowel_base(c),
                matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y'),
                "char {c}"
            );
        }
    }

    #[test]
    fn the_case_does_not_change_the_composed_character() {
        let lower = Letter::plain('a');
        let upper = Letter::with_case('a', Shape::Plain, true).expect("a is valid");
        assert_eq!(compose(lower, Tone::Acute), compose(upper, Tone::Acute));
    }
}
