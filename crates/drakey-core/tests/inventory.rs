//! The Vietnamese character inventory, generated (`09-spec-charset.md` §6).
//!
//! The plan asks for the inventory to be *generated*, not hand-listed: every
//! base letter, shape, tone and case is enumerated, and the test asserts the
//! exact number of characters, the round-trip through NFC and NFD, the
//! round-trip through the word model and the production of every character
//! by the method layer (Telex). A character can therefore never be silently
//! dropped: the count is asserted, so a new shape or tone changes the test.

use drakey_core::{
    compose, to_nfc, to_nfd, Action, Engine, Letter, Options, Shape, Tone, ToneStyle, UnicodeForm,
    Word,
};

/// The twelve vowels: the base letter and the shape that belongs to it.
///
/// The order is the order of the composition table, so the generated
/// inventory is stable.
const VOWELS: [(char, Shape); 12] = [
    ('a', Shape::Plain),
    ('a', Shape::Breve),
    ('a', Shape::Circumflex),
    ('e', Shape::Plain),
    ('e', Shape::Circumflex),
    ('i', Shape::Plain),
    ('o', Shape::Plain),
    ('o', Shape::Circumflex),
    ('o', Shape::Horn),
    ('u', Shape::Plain),
    ('u', Shape::Horn),
    ('y', Shape::Plain),
];

/// The six tones, in the order of the tone table.
const TONES: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::Dot,
];

/// One character of the inventory: how to write it and how to type it.
struct Item {
    /// The base letter, lowercase.
    base: char,
    /// The shape of the letter.
    shape: Shape,
    /// The tone of the syllable.
    tone: Tone,
    /// True when the character is uppercase.
    upper: bool,
    /// The Telex keys that produce the character.
    keys: String,
}

impl Item {
    /// The character itself.
    fn character(&self) -> char {
        let composed = compose(
            Letter {
                base: self.base,
                shape: self.shape,
                upper: self.upper,
            },
            self.tone,
        )
        .unwrap_or(self.base);
        if self.upper {
            composed.to_uppercase().next().unwrap_or(composed)
        } else {
            composed
        }
    }
}

/// The Telex keys that give the base letter its shape.
fn shape_keys(base: char, shape: Shape) -> &'static str {
    match (base, shape) {
        ('a', Shape::Plain) => "a",
        ('a', Shape::Breve) => "aw",
        ('a', Shape::Circumflex) => "aa",
        ('e', Shape::Plain) => "e",
        ('e', Shape::Circumflex) => "ee",
        ('i', Shape::Plain) => "i",
        ('o', Shape::Plain) => "o",
        ('o', Shape::Circumflex) => "oo",
        ('o', Shape::Horn) => "ow",
        ('u', Shape::Plain) => "u",
        ('u', Shape::Horn) => "uw",
        ('y', Shape::Plain) => "y",
        // `đ` is written with the stroke rule, not with a shape key.
        ('d', Shape::Stroke) => "d",
        _ => "",
    }
}

/// The Telex key that gives the syllable its tone.
fn tone_key(tone: Tone) -> Option<char> {
    match tone {
        Tone::None => None,
        Tone::Acute => Some('s'),
        Tone::Grave => Some('f'),
        Tone::Hook => Some('r'),
        Tone::Tilde => Some('x'),
        Tone::Dot => Some('j'),
    }
}

/// The whole inventory: every vowel, shape, tone and case, plus `đ`/`Đ`.
///
/// The lower case and the upper case of a character are neighbours: the
/// inventory is built in pairs.
fn inventory() -> Vec<Item> {
    let mut items = Vec::new();
    for (base, shape) in VOWELS {
        for tone in TONES {
            for upper in [false, true] {
                let mut keys = String::from(shape_keys(base, shape));
                if upper {
                    // Only the base letter carries the case; the modifier
                    // keys are typed in lower case.
                    let capital = base.to_uppercase().to_string();
                    keys = keys.replacen(base, &capital, 1);
                }
                if let Some(key) = tone_key(tone) {
                    keys.push(key);
                }
                items.push(Item {
                    base,
                    shape,
                    tone,
                    upper,
                    keys,
                });
            }
        }
    }
    // `đ` has no tone in Vietnamese, so it is listed on its own.
    for upper in [false, true] {
        items.push(Item {
            base: 'd',
            shape: Shape::Stroke,
            tone: Tone::None,
            upper,
            keys: if upper { "DD" } else { "dd" }.to_string(),
        });
    }
    items
}

/// Types the keys and returns what the host would show.
fn type_keys(keys: &str, form: UnicodeForm) -> String {
    let mut engine = Engine::new(Options {
        unicode: form,
        ..Options::default()
    });
    let mut buffer = String::new();
    for ch in keys.chars() {
        if let Action::Replace { before, text } = engine.key(ch) {
            let keep = buffer.chars().count().saturating_sub(before);
            buffer = buffer.chars().take(keep).collect();
            buffer.push_str(&text);
        }
    }
    buffer
}

#[test]
fn the_inventory_has_the_expected_size() {
    // Twelve vowels, six tones, two cases, plus `đ` and `Đ`.
    assert_eq!(inventory().len(), 12 * 6 * 2 + 2);
}

#[test]
fn every_character_round_trips_through_the_forms() {
    for item in inventory() {
        let ch = item.character();
        let text = ch.to_string();
        let decomposed = to_nfd(&text);
        assert_eq!(to_nfc(&decomposed), text, "the round trip of {ch}");
        assert_eq!(to_nfd(&to_nfc(&text)), decomposed, "the round trip of {ch}");
    }
}

#[test]
fn every_character_survives_the_word_model() {
    for item in inventory() {
        let ch = item.character();
        let word = Word::parse(&ch.to_string());
        assert_eq!(
            word.render(ToneStyle::Old),
            ch.to_string(),
            "the word model lost {ch}"
        );
    }
}

#[test]
fn every_character_is_produced_by_the_method() {
    for item in inventory() {
        let ch = item.character();
        assert_eq!(
            type_keys(&item.keys, UnicodeForm::Nfc),
            ch.to_string(),
            "the keys {:?} did not produce {ch}",
            item.keys
        );
    }
}

#[test]
fn every_character_is_produced_by_the_method_in_the_decomposed_form() {
    for item in inventory() {
        let ch = item.character();
        assert_eq!(
            type_keys(&item.keys, UnicodeForm::Nfd),
            to_nfd(&ch.to_string()),
            "the keys {:?} did not produce {ch}",
            item.keys
        );
    }
}

#[test]
fn the_upper_case_characters_are_the_upper_case_of_the_lower_case_ones() {
    for pair in inventory().chunks(2) {
        let (lower, upper) = match pair {
            [lower, upper] => (lower, upper),
            _ => continue,
        };
        assert!(!lower.upper, "the first item of a pair is lower case");
        assert!(upper.upper, "the second item of a pair is upper case");
        assert_eq!(
            upper.character(),
            lower
                .character()
                .to_uppercase()
                .next()
                .unwrap_or(lower.character()),
            "the upper case of {} differs",
            lower.character()
        );
    }
}
