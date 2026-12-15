//! Unicode output forms for Vietnamese text.
//!
//! Vietnamese has a precomposed character for every letter, shape and tone
//! combination, so the engine produces NFC by default
//! (`docs/planning/09-spec-charset.md` §2). Two things make the form
//! explicit:
//!
//! * some legacy tools want NFD (base letter plus combining marks), so the
//!   engine can be asked for it;
//! * a host that reports the text around the caret may use either form, so
//!   the safety check of the session compares texts of the same form.
//!
//! The conversion covers the Vietnamese repertoire only: the letters of
//! [`crate::letter`] and the combining marks that build them. Every other
//! character is passed through unchanged, so a conversion never loses or
//! invents text.

use crate::letter::{compose, decompose, Letter, Shape};
use crate::tone::Tone;

/// Combining mark of the circumflex shape (U+0302).
const CIRCUMFLEX: char = '\u{0302}';
/// Combining mark of the breve shape (U+0306).
const BREVE: char = '\u{0306}';
/// Combining mark of the horn shape (U+031B).
const HORN: char = '\u{031B}';
/// Combining mark of the stroke shape (U+0335).
/// The stroke of `đ` is not a combining mark in Unicode: `đ` has no canonical
/// decomposition, so the stroke is never split off or composed (see `to_nfd`).
const STROKE: char = '\u{0335}';

/// The Unicode form of the text the engine produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnicodeForm {
    /// Precomposed characters: `việt`.
    #[default]
    Nfc,
    /// Base letter plus combining marks: `v`, `i`, `e`+U+0302+U+0323, `t`.
    Nfd,
}

impl UnicodeForm {
    /// The short name of the form, for the CLI and diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            UnicodeForm::Nfc => "nfc",
            UnicodeForm::Nfd => "nfd",
        }
    }

    /// Parses a form name (`nfc`, `nfd`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "nfc" | "unicode_nfc" => Some(UnicodeForm::Nfc),
            "nfd" | "unicode_nfd" => Some(UnicodeForm::Nfd),
            _ => None,
        }
    }
}

/// A combining mark that takes part in a Vietnamese letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// The shape of the letter (`ă`, `â`, `ê`, `ô`, `ơ`, `ư`, `đ`).
    Shape(Shape),
    /// The tone of the syllable.
    Tone(Tone),
}

/// The combining mark of a shape.
fn shape_mark(shape: Shape) -> Option<char> {
    match shape {
        Shape::Plain => None,
        Shape::Breve => Some(BREVE),
        Shape::Circumflex => Some(CIRCUMFLEX),
        Shape::Horn => Some(HORN),
        Shape::Stroke => Some(STROKE),
    }
}

/// The mark a combining character stands for.
fn mark(ch: char) -> Option<Mark> {
    match ch {
        CIRCUMFLEX => Some(Mark::Shape(Shape::Circumflex)),
        BREVE => Some(Mark::Shape(Shape::Breve)),
        HORN => Some(Mark::Shape(Shape::Horn)),
        '\u{0300}' => Some(Mark::Tone(Tone::Grave)),
        '\u{0301}' => Some(Mark::Tone(Tone::Acute)),
        '\u{0303}' => Some(Mark::Tone(Tone::Tilde)),
        '\u{0309}' => Some(Mark::Tone(Tone::Hook)),
        '\u{0323}' => Some(Mark::Tone(Tone::Dot)),
        _ => None,
    }
}

/// The parts of a precomposed Vietnamese character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Parts {
    /// The base letter, lowercase.
    base: char,
    /// The shape of the letter.
    shape: Shape,
    /// The tone of the syllable.
    tone: Tone,
    /// True when the character was uppercase.
    upper: bool,
}

/// Splits a precomposed character into base letter, shape and tone.
///
/// Returns `None` for every character that is not a precomposed Vietnamese
/// character, including `Đ`: the uppercase stroke letter has no canonical
/// decomposition, so it is left alone.
fn split(ch: char) -> Option<Parts> {
    let mut lowercase = ch.to_lowercase();
    let lower = lowercase.next()?;
    if lowercase.next().is_some() {
        // A lowercase mapping with more than one character is not ours.
        return None;
    }
    let upper = ch.is_uppercase();
    if upper {
        let mut uppercase = lower.to_uppercase();
        let round_trip = uppercase.next()?;
        if uppercase.next().is_some() || round_trip != ch {
            return None;
        }
    }
    let (base, shape, tone) = decompose(lower)?;
    if upper && shape == Shape::Stroke {
        return None;
    }
    Some(Parts {
        base,
        shape,
        tone,
        upper,
    })
}

/// The canonical combining class of the marks a Vietnamese letter takes.
///
/// NFD writes the marks of a letter in ascending class. Horn is 216, dot below
/// is 220, and the other marks are 230, so `ệ` is `e` + dot below + circumflex
/// and `ợ` is `o` + horn + dot below.
fn combining_class(mark: char) -> u8 {
    match mark {
        HORN => 216,
        '\u{0323}' => 220,
        _ => 230,
    }
}

/// Rewrites the text in NFD: base letter plus combining marks.
///
/// Characters outside the Vietnamese repertoire are passed through unchanged,
/// so the conversion never loses text. `đ` is passed through too: it has no
/// canonical decomposition, so its NFD is itself (and the stroke that the
/// engine uses internally is not a mark of the text).
#[must_use]
pub fn to_nfd(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let Some(parts) = split(ch) else {
            out.push(ch);
            continue;
        };
        if parts.shape == Shape::Stroke {
            out.push(ch);
            continue;
        }
        let base = if parts.upper {
            parts.base.to_ascii_uppercase()
        } else {
            parts.base
        };
        out.push(base);
        // At most one shape and one tone: write them in canonical order.
        let shape = shape_mark(parts.shape);
        let tone = parts.tone.combining().chars().next();
        match (shape, tone) {
            (Some(shape), Some(tone)) if combining_class(tone) < combining_class(shape) => {
                out.push(tone);
                out.push(shape);
            }
            (Some(shape), Some(tone)) => {
                out.push(shape);
                out.push(tone);
            }
            (Some(mark), None) | (None, Some(mark)) => out.push(mark),
            (None, None) => {}
        }
    }
    out
}

/// Rewrites the text in NFC: precomposed characters.
///
/// Base letters followed by combining marks are composed when the
/// combination exists in Vietnamese; everything else is passed through
/// unchanged, so no text is lost.
///
/// A base that already carries a shape (`ư`, `â`, `ê`, `ơ`, `ă`) is taken
/// apart first, so a tone mark that follows it is composed with the shape and
/// not with the base: `ư` + U+0301 becomes `ứ` and not `ư` + U+0301. Hosts
/// that report the shaped base in its precomposed form and the tone as a
/// combining mark would otherwise be compared with the engine output as if
/// the two texts were different.
#[must_use]
pub fn to_nfc(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < chars.len() {
        let Some(ch) = chars.get(index).copied() else {
            break;
        };
        // The base of the cluster: a plain letter, or a letter that already
        // carries a shape (and maybe a tone) of its own.
        let (base, mut shape, mut tone, upper) = base_of(ch);
        let mut cursor = index + 1;
        while let Some(next) = chars.get(cursor) {
            match mark(*next) {
                Some(Mark::Shape(found)) if shape == Shape::Plain => {
                    shape = found;
                    cursor += 1;
                }
                Some(Mark::Tone(found)) if tone == Tone::None => {
                    tone = found;
                    cursor += 1;
                }
                _ => break,
            }
        }
        if let Some(composed) = compose_letter(base, shape, tone, upper) {
            out.push_str(&composed);
            index = cursor;
            continue;
        }
        // The combination does not exist in Vietnamese: the base is written as
        // it is and the marks are handled on their own.
        out.push(ch);
        index += 1;
    }
    out
}

/// The base letter, the shape, the tone and the case of one character.
///
/// A character that is not a precomposed Vietnamese character is its own
/// base.
fn base_of(ch: char) -> (char, Shape, Tone, bool) {
    if ch.is_ascii() {
        // The plain letters are the hot path of the conversion.
        return (
            ch.to_ascii_lowercase(),
            Shape::Plain,
            Tone::None,
            ch.is_uppercase(),
        );
    }
    match split(ch) {
        Some(parts) => (parts.base, parts.shape, parts.tone, parts.upper),
        None => (ch, Shape::Plain, Tone::None, false),
    }
}

/// Composes a base letter and its marks into one character.
fn compose_letter(base: char, shape: Shape, tone: Tone, upper: bool) -> Option<String> {
    let letter = Letter { base, shape, upper };
    let composed = compose(letter, tone)?;
    if upper {
        Some(composed.to_uppercase().collect())
    } else {
        Some(composed.to_string())
    }
}

/// True when the character is a combining mark.
///
/// The blocks are the ones the Vietnamese marks live in (the combining
/// diacritical marks) and the marks of the neighbouring scripts; the engine
/// never produces anything else.
fn is_combining_mark(ch: char) -> bool {
    matches!(ch as u32,
        0x0300..=0x036F   // combining diacritical marks
        | 0x0483..=0x0489 // Cyrillic
        | 0x0591..=0x05BD // Hebrew
        | 0x0610..=0x061A // Arabic
        | 0x064B..=0x065F // Arabic
        | 0x0670          // Arabic
        | 0x06D6..=0x06DC // Arabic
        | 0x0711          // Syriac
        | 0x0730..=0x074A // Syriac
        | 0x07A6..=0x07B0 // NKo
        | 0x07EB..=0x07F3 // NKo
        | 0x1AB0..=0x1AFF // combining diacritical marks extended
        | 0x1DC0..=0x1DFF // combining diacritical marks supplement
        | 0x20D0..=0x20F0 // combining diacritical marks for symbols
        | 0xFE20..=0xFE2F // combining half marks
    )
}

/// The number of code points two texts share at the start.
///
/// The texts are compared by grapheme cluster, so the common prefix never
/// ends inside a letter: a base character and the marks that belong to it are
/// one unit. A replacement therefore never splits a letter in half, and the
/// caret never comes to rest between a base and its mark.
///
/// The count is in code points, because that is what the host deletes
/// (`docs/planning/07-spec-engine.md` §10).
#[must_use]
pub fn common_prefix_clusters(a: &str, b: &str) -> usize {
    let mut left = a.chars().peekable();
    let mut right = b.chars().peekable();
    let mut count = 0usize;
    while let Some(base_a) = left.next() {
        let Some(base_b) = right.next() else {
            break;
        };
        if base_a != base_b {
            break;
        }
        // The marks of the two clusters have to be the same, otherwise the
        // whole cluster is replaced.
        let mut marks = 0usize;
        loop {
            let mark_a = left.peek().copied().filter(|ch| is_combining_mark(*ch));
            let mark_b = right.peek().copied().filter(|ch| is_combining_mark(*ch));
            match (mark_a, mark_b) {
                (Some(mark_a), Some(mark_b)) if mark_a == mark_b => {
                    left.next();
                    right.next();
                    marks += 1;
                }
                (None, None) => break,
                // The clusters differ: the common prefix ends before the
                // base, so the whole cluster is replaced.
                _ => return count,
            }
        }
        count += 1 + marks;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::{common_prefix_clusters, to_nfc, to_nfd, UnicodeForm};

    #[test]
    fn the_forms_have_names() {
        assert_eq!(UnicodeForm::default().name(), "nfc");
        assert_eq!(UnicodeForm::Nfd.name(), "nfd");
        assert_eq!(UnicodeForm::parse("NFD"), Some(UnicodeForm::Nfd));
        assert_eq!(UnicodeForm::parse("nope"), None);
    }

    #[test]
    fn nfd_splits_the_letters() {
        assert_eq!(to_nfd("việt"), "vie\u{0323}\u{0302}t");
        assert_eq!(to_nfd("ă"), "a\u{0306}");
        assert_eq!(to_nfd("ư"), "u\u{031B}");
        assert_eq!(to_nfd("đ"), "đ");
        assert_eq!(to_nfd("Đ"), "Đ");
    }

    #[test]
    fn nfd_writes_the_marks_in_canonical_order() {
        // Dot below (class 220) comes before circumflex, breve and acute (230);
        // horn (216) comes before dot below.
        assert_eq!(to_nfd("ệ"), "e\u{0323}\u{0302}");
        assert_eq!(to_nfd("ặ"), "a\u{0323}\u{0306}");
        assert_eq!(to_nfd("ợ"), "o\u{031B}\u{0323}");
        assert_eq!(to_nfd("ấ"), "a\u{0302}\u{0301}");
    }

    #[test]
    fn nfd_keeps_the_case() {
        assert_eq!(to_nfd("Việt"), "Vie\u{0323}\u{0302}t");
        assert_eq!(to_nfd("Ê"), "E\u{0302}");
    }

    #[test]
    fn nfc_composes_the_letters() {
        assert_eq!(to_nfc("vie\u{0302}\u{0323}t"), "việt");
        assert_eq!(to_nfc("a\u{0306}"), "ă");
        assert_eq!(to_nfc("u\u{031B}"), "ư");
        // The stroke alone is not a combining mark of Vietnamese: it stays.
        assert_eq!(to_nfc("d\u{0335}"), "d\u{0335}");
        assert_eq!(to_nfc("đ"), "đ");
    }

    #[test]
    fn nfc_composes_a_tone_onto_a_shaped_base() {
        // The host reports the shape in its precomposed form and the tone as
        // a combining mark: the two must become one character.
        assert_eq!(to_nfc("ư\u{0301}"), "ứ");
        assert_eq!(to_nfc("â\u{0300}"), "ầ");
        assert_eq!(to_nfc("ơ\u{0323}"), "ợ");
        assert_eq!(to_nfc("ă\u{0303}"), "ẵ");
        assert_eq!(to_nfc("Ư\u{0301}"), "Ứ");
        assert_eq!(to_nfc("Ê\u{0300}"), "Ề");
    }

    #[test]
    fn nfc_keeps_a_combination_that_vietnamese_does_not_have() {
        // There is no tone on `đ`: the mark stays where it is.
        assert_eq!(to_nfc("đ\u{0301}"), "đ\u{0301}");
    }

    #[test]
    fn nfc_leaves_a_precomposed_letter_alone() {
        for text in ["việt", "Tiếng", "Đường", "ơ ư ă â ê ô đ", "Đ"] {
            assert_eq!(to_nfc(text), text, "the text {text} changed");
        }
    }

    #[test]
    fn the_conversion_round_trips() {
        for text in ["việt", "Tiếng", "Đường", "ơ ư ă â", "đ Đ"] {
            assert_eq!(to_nfc(&to_nfd(text)), text, "round trip of {text}");
        }
    }

    #[test]
    fn the_conversion_is_idempotent() {
        for text in ["việt", "Tiếng", "Đường"] {
            assert_eq!(to_nfd(&to_nfd(text)), to_nfd(text));
            assert_eq!(to_nfc(&to_nfc(text)), to_nfc(text));
        }
    }

    #[test]
    fn the_common_prefix_never_ends_inside_a_letter() {
        // The base and its mark are one unit: the prefix stops before the
        // base, so the whole letter is replaced.
        assert_eq!(common_prefix_clusters("vie", "vie\u{0302}"), 2);
        assert_eq!(common_prefix_clusters("vie\u{0302}", "vie"), 2);
        assert_eq!(
            common_prefix_clusters("vie\u{0302}", "vie\u{0302}\u{0323}"),
            2
        );
    }

    #[test]
    fn the_common_prefix_counts_the_code_points_it_shares() {
        assert_eq!(common_prefix_clusters("", "abc"), 0);
        assert_eq!(common_prefix_clusters("abc", ""), 0);
        assert_eq!(common_prefix_clusters("abc", "abc"), 3);
        assert_eq!(common_prefix_clusters("abc", "abd"), 2);
        assert_eq!(common_prefix_clusters("vi\u{1EC7}t", "vi\u{1EC7}t"), 4);
    }

    #[test]
    fn other_text_is_untouched() {
        assert_eq!(to_nfd("hello"), "hello");
        assert_eq!(to_nfc("hello"), "hello");
        assert_eq!(to_nfd("emoji ✨"), "emoji ✨");
        assert_eq!(to_nfc("emoji ✨"), "emoji ✨");
    }
}
