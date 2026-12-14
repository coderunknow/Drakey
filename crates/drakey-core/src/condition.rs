//! Conditions a method rule may carry (`docs/planning/08-spec-methods.md` §3.2).
//!
//! A condition is checked on the word before the rule fires. When it does not
//! hold, the rule does not apply and the next rule is tried, as if the key did
//! not match. A rule with several conditions needs all of them to hold.

use crate::letter::Shape;
use crate::syllable::Word;
use crate::tone::Tone;

/// Where in the token a rule may fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// Only while the token holds no letters.
    Start,
    /// Only after the token holds at least one letter.
    End,
    /// Anywhere in the token.
    Any,
}

/// A condition on the word a rule fires on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// The word has a vowel (`true`) or none (`false`).
    HasVowel(bool),
    /// The word is empty (`true`) or holds letters (`false`).
    NoLetters(bool),
    /// The key is at the start or the end of the token.
    Position(Position),
    /// The word carries a tone (`true`) or none (`false`).
    TonePresent(bool),
    /// The vowel a shape rule would shape does not already carry that shape (`true`).
    ///
    /// Only a shape rule can carry this condition; the loader refuses it elsewhere.
    ShapeAbsentFor(bool),
    /// The rime, from the first vowel to the end of the word, has one of these
    /// base letters. Shapes and tones are ignored: `uo` matches `ươ` and `uô`.
    RimeIn(Box<[String]>),
    /// The last letter of the word has one of these base letters.
    PrecededBy(Box<[char]>),
    /// Every condition holds.
    All(Box<[Condition]>),
    /// At least one condition holds.
    Any(Box<[Condition]>),
    /// The condition does not hold.
    Not(Box<Condition>),
}

impl Condition {
    /// Whether the condition holds for `word`.
    ///
    /// `target` is the vowel a shape rule would shape, with the shape it would
    /// give it; other rules pass `None`.
    #[must_use]
    pub fn holds(&self, word: &Word, target: Option<(usize, Shape)>) -> bool {
        match self {
            Condition::HasVowel(want) => word.has_vowel() == *want,
            Condition::NoLetters(want) => word.is_empty() == *want,
            Condition::Position(Position::Start) => word.is_empty(),
            Condition::Position(Position::End) => !word.is_empty(),
            Condition::Position(Position::Any) => true,
            Condition::TonePresent(want) => (word.tone() != Tone::None) == *want,
            Condition::ShapeAbsentFor(want) => {
                target.and_then(|(index, shape)| {
                    word.letter(index).map(|letter| letter.shape != shape)
                }) == Some(*want)
            }
            Condition::RimeIn(rimes) => {
                let rime = rime_bases(word);
                rimes.iter().any(|item| item.as_str() == rime.as_str())
            }
            Condition::PrecededBy(bases) => word
                .letters()
                .last()
                .is_some_and(|letter| bases.contains(&letter.base)),
            Condition::All(items) => items.iter().all(|item| item.holds(word, target)),
            Condition::Any(items) => items.iter().any(|item| item.holds(word, target)),
            Condition::Not(inner) => !inner.holds(word, target),
        }
    }
}

/// The base letters from the first vowel of the word to its end.
fn rime_bases(word: &Word) -> String {
    let letters = word.letters();
    match letters.iter().position(|letter| letter.is_vowel()) {
        Some(first) => letters
            .iter()
            .skip(first)
            .map(|letter| letter.base)
            .collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Condition, Position};
    use crate::letter::Shape;
    use crate::syllable::Word;
    use crate::tone::Tone;

    #[test]
    fn the_word_state_is_read() {
        let empty = Word::new();
        assert!(Condition::NoLetters(true).holds(&empty, None));
        assert!(Condition::Position(Position::Start).holds(&empty, None));
        assert!(!Condition::HasVowel(true).holds(&empty, None));
        let consonants = Word::parse("bc");
        assert!(Condition::HasVowel(false).holds(&consonants, None));
        assert!(Condition::Position(Position::End).holds(&consonants, None));
        assert!(!Condition::Position(Position::Start).holds(&consonants, None));
    }

    #[test]
    fn the_tone_is_read() {
        let mut word = Word::parse("ba");
        assert!(Condition::TonePresent(false).holds(&word, None));
        word.set_tone(Tone::Acute);
        assert!(Condition::TonePresent(true).holds(&word, None));
    }

    #[test]
    fn the_rime_and_the_last_letter_are_read() {
        let word = Word::parse("tuo");
        assert!(Condition::RimeIn(vec!["uo".to_string()].into_boxed_slice()).holds(&word, None));
        assert!(!Condition::RimeIn(vec!["u".to_string()].into_boxed_slice()).holds(&word, None));
        assert!(Condition::PrecededBy(vec!['o'].into_boxed_slice()).holds(&word, None));
    }

    #[test]
    fn a_shape_already_on_the_target_is_seen() {
        let mut word = Word::new();
        assert!(word.push_shaped('o', Shape::Horn));
        let target = Some((0, Shape::Horn));
        assert!(!Condition::ShapeAbsentFor(true).holds(&word, target));
        assert!(Condition::ShapeAbsentFor(false).holds(&word, target));
        assert!(!Condition::ShapeAbsentFor(true).holds(&word, None));
    }

    #[test]
    fn the_compositions_combine() {
        let word = Word::parse("a");
        let vowel = Condition::HasVowel(true);
        let no_tone = Condition::Not(Box::new(Condition::TonePresent(true)));
        let both = Condition::All(vec![vowel.clone(), no_tone.clone()].into_boxed_slice());
        assert!(both.holds(&word, None));
        let either = Condition::Any(vec![Condition::HasVowel(false), no_tone].into_boxed_slice());
        assert!(either.holds(&word, None));
        assert!(!Condition::Not(Box::new(vowel)).holds(&word, None));
    }
}
