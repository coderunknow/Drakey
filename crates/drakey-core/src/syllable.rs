//! Syllable model: letters, tone placement and spelling validation.
//!
//! Tone placement follows the two accepted conventions ("old"/"new" style).
//! They differ only for open syllables whose nucleus is `oa`, `oe` or `uy`
//! (for example `hòa`/`hoà`, `khỏe`/`khoẻ`, `thủy`/`thuỷ`); see
//! `docs/planning/07-spec-engine.md`.

use crate::letter::{compose, decompose, Letter, Shape};
use crate::tone::Tone;
use crate::unicode::UnicodeForm;

/// Conventions for where the tone mark is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneStyle {
    /// `hòa`, `khỏe`, `thủy` (UniKey default, "kiểu cũ").
    #[default]
    Old,
    /// `hoà`, `khoẻ`, `thuỷ` (school textbook style, "kiểu mới").
    New,
}

impl ToneStyle {
    /// The short name of the style, for the CLI and the configuration file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            ToneStyle::Old => "old",
            ToneStyle::New => "new",
        }
    }

    /// Parses a style name (`old`, `new`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "old" | "cu" => Some(ToneStyle::Old),
            "new" | "moi" => Some(ToneStyle::New),
            _ => None,
        }
    }
}

/// A word being composed: ordered letters plus at most one tone.
///
/// Every letter carries the case the user typed it in, so the rendering never
/// invents capitals: `V` + `iệt` is `Việt`, not `VIỆT`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Word {
    letters: Vec<Letter>,
    tone: Tone,
}

impl Word {
    /// Empty word.
    #[must_use]
    pub fn new() -> Self {
        Word {
            letters: Vec::new(),
            tone: Tone::None,
        }
    }

    /// Letters in typing order.
    #[must_use]
    pub fn letters(&self) -> &[Letter] {
        &self.letters
    }

    /// Number of letters.
    #[must_use]
    pub fn len(&self) -> usize {
        self.letters.len()
    }

    /// True when no letter has been typed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// Current tone.
    #[must_use]
    pub fn tone(&self) -> Tone {
        self.tone
    }

    /// Replace the tone.
    pub fn set_tone(&mut self, tone: Tone) {
        self.tone = tone;
    }

    /// Append a plain lowercase letter.
    pub fn push(&mut self, base: char) {
        self.letters.push(Letter::plain(base));
    }

    /// Append a plain letter with an explicit case.
    pub fn push_case(&mut self, base: char, upper: bool) {
        self.letters.push(Letter {
            base,
            shape: Shape::Plain,
            upper,
        });
    }

    /// Append a letter with a shape, if the combination exists.
    ///
    /// A plain shape is always accepted (it is how consonants are pushed).
    pub fn push_shaped(&mut self, base: char, shape: Shape) -> bool {
        self.push_shaped_case(base, shape, false)
    }

    /// Append a letter with a shape and an explicit case.
    pub fn push_shaped_case(&mut self, base: char, shape: Shape, upper: bool) -> bool {
        if shape == Shape::Plain {
            self.letters.push(Letter {
                base,
                shape: Shape::Plain,
                upper,
            });
            return true;
        }
        match Letter::with_case(base, shape, upper) {
            Some(letter) => {
                self.letters.push(letter);
                true
            }
            None => false,
        }
    }

    /// Remove the last letter, returning it.
    pub fn pop(&mut self) -> Option<Letter> {
        self.letters.pop()
    }

    /// True when the word contains a vowel.
    #[must_use]
    pub fn has_vowel(&self) -> bool {
        self.letters.iter().any(Letter::is_vowel)
    }

    /// Position of the last vowel whose base is in `bases`.
    #[must_use]
    pub fn last_vowel_of(&self, bases: &[char]) -> Option<usize> {
        self.letters
            .iter()
            .rposition(|l| l.is_vowel() && bases.contains(&l.base))
    }

    /// Mutable access to a letter by position.
    pub fn letter_mut(&mut self, index: usize) -> Option<&mut Letter> {
        self.letters.get_mut(index)
    }

    /// Read a letter by position.
    #[must_use]
    pub fn letter(&self, index: usize) -> Option<&Letter> {
        self.letters.get(index)
    }

    /// Drop the tone and every shape, keeping the base letters.
    pub fn clear_diacritics(&mut self) {
        self.tone = Tone::None;
        for letter in &mut self.letters {
            letter.shape = Shape::Plain;
        }
    }

    /// True when any tone or shape is present.
    #[must_use]
    pub fn has_diacritics(&self) -> bool {
        self.tone != Tone::None || self.letters.iter().any(|l| l.shape.is_modified())
    }

    /// True when the word starts with `qu` or `gi`, which are onsets.
    ///
    /// The `u`/`i` of an onset never carries the tone (`quà`, `già`).
    fn has_onset_vowel(&self) -> bool {
        let Some(first) = self.letters.first() else {
            return false;
        };
        let Some(second) = self.letters.get(1) else {
            return false;
        };
        matches!(
            (first.base, second.base, second.shape),
            ('q', 'u', Shape::Plain) | ('g', 'i', Shape::Plain)
        )
    }

    /// The positions of the vowels that can carry the tone.
    ///
    /// The `u`/`i` of a `qu`/`gi` onset is skipped, but only when another vowel
    /// follows it: on its own (`qu`) it is the only vowel and keeps the tone.
    fn tone_vowels(&self) -> impl Iterator<Item = usize> + '_ {
        let total = self.letters.iter().filter(|l| l.is_vowel()).count();
        let skip_onset = total > 1 && self.has_onset_vowel();
        self.letters
            .iter()
            .enumerate()
            .filter(move |(index, letter)| letter.is_vowel() && !(skip_onset && *index == 1))
            .map(|(index, _)| index)
    }

    /// Index of the letter that receives the tone, or `None` when the word has
    /// no vowel.
    ///
    /// Rules, in order:
    /// 1. a shaped vowel (ă â ê ô ơ ư) always takes the tone; the last one wins;
    /// 2. with a final consonant, the last vowel takes it;
    /// 3. a three-vowel nucleus takes it on the middle vowel;
    /// 4. a two-vowel open nucleus takes it on the first vowel, except
    ///    `oa`/`oe`/`uy` in new style, which take it on the second.
    #[must_use]
    pub fn tone_target(&self, style: ToneStyle) -> Option<usize> {
        // The vowel positions are kept inline: a syllable has at most three
        // vowels, and the fallback keeps the exact "middle" rule for the
        // pathological case of a word with more than eight vowels.
        let mut slots = [0usize; 8];
        let mut count = 0usize;
        let mut first = None;
        let mut second = None;
        let mut last = None;
        let mut last_shaped = None;
        for index in self.tone_vowels() {
            if let Some(slot) = slots.get_mut(count) {
                *slot = index;
            }
            match count {
                0 => first = Some(index),
                1 => second = Some(index),
                _ => {}
            }
            last = Some(index);
            if self
                .letters
                .get(index)
                .map(|l| l.shape.is_modified())
                .unwrap_or(false)
            {
                last_shaped = Some(index);
            }
            count += 1;
        }
        if count == 0 {
            return None;
        }
        if let Some(index) = last_shaped {
            return Some(index);
        }
        let last = last?;
        if self
            .letters
            .iter()
            .skip(last.saturating_add(1))
            .any(|l| !l.is_vowel())
        {
            return Some(last);
        }
        match count {
            1 => first,
            2 => {
                let first_index = first?;
                let second_index = second?;
                let pair = (
                    self.letters.get(first_index)?.base,
                    self.letters.get(second_index)?.base,
                );
                let second_in_new_style =
                    style == ToneStyle::New && matches!(pair, ('o', 'a') | ('o', 'e') | ('u', 'y'));
                if second_in_new_style {
                    Some(second_index)
                } else {
                    Some(first_index)
                }
            }
            _ => {
                let middle = count / 2;
                match slots.get(middle) {
                    Some(index) => Some(*index),
                    None => self.tone_vowels().nth(middle),
                }
            }
        }
    }

    /// Render the word as text, placing the tone according to `style`.
    ///
    /// Each letter keeps the case it was typed in; the tone mark carries no
    /// case of its own.
    #[must_use]
    pub fn render(&self, style: ToneStyle) -> String {
        let target = if self.tone == Tone::None {
            None
        } else {
            self.tone_target(style)
        };
        let mut out = String::with_capacity(self.letters.len());
        for (index, letter) in self.letters.iter().enumerate() {
            let tone = if Some(index) == target {
                self.tone
            } else {
                Tone::None
            };
            // Unrenderable combination: fall back to the bare base so the
            // engine can never emit a wrong character.
            let composed = compose(*letter, tone).unwrap_or(letter.base);
            if letter.upper {
                out.extend(composed.to_uppercase());
            } else {
                out.push(composed);
            }
        }
        out
    }

    /// The word as text in the given Unicode form.
    ///
    /// NFC is what the engine produces by default; NFD exists for the tools
    /// that expect base letters plus combining marks
    /// (`docs/planning/09-spec-charset.md` §2).
    #[must_use]
    pub fn render_form(&self, style: ToneStyle, form: UnicodeForm) -> String {
        let text = self.render(style);
        match form {
            UnicodeForm::Nfc => text,
            UnicodeForm::Nfd => crate::unicode::to_nfd(&text),
        }
    }

    /// Build a word from precomposed Vietnamese text.
    ///
    /// Unknown characters are appended as plain lowercase letters, so the
    /// result always renders back to something close to the input. At most one
    /// tone is kept (the last one seen), which matches how syllables work.
    /// The case of every character is preserved.
    #[must_use]
    pub fn parse(text: &str) -> Word {
        let mut word = Word::new();
        let mut tone = Tone::None;
        for ch in text.chars() {
            let lower = ch.to_lowercase().next().unwrap_or(ch);
            match decompose(lower) {
                Some((base, shape, t)) => {
                    if t != Tone::None {
                        tone = t;
                    }
                    word.push_shaped_case(base, shape, ch.is_uppercase());
                }
                None => word.push_case(ch.to_ascii_lowercase(), ch.is_uppercase()),
            }
        }
        word.set_tone(tone);
        word
    }

    /// Concatenated base letters, ignoring shapes.
    #[must_use]
    pub fn bases(&self) -> String {
        self.letters.iter().map(|l| l.base).collect()
    }

    /// True when the word is a structurally valid Vietnamese syllable.
    ///
    /// Approximation of spelling rules: onset, nucleus and coda are checked
    /// against curated inventories, plus the `c`/`k`, `g`/`gh`, `ng`/`ngh` and
    /// `qu` constraints. It accepts rare but legal clusters and rejects
    /// impossible ones; it is not a dictionary.
    #[must_use]
    pub fn is_valid_syllable(&self) -> bool {
        if !self.has_vowel() {
            return false;
        }
        let first_vowel = self.letters.iter().position(Letter::is_vowel).unwrap_or(0);
        let last_vowel = self.letters.iter().rposition(Letter::is_vowel).unwrap_or(0);

        // `qu` and `gi` are onsets when a further vowel follows.
        let mut onset_end = first_vowel;
        let bases = self.bases();
        let bytes = bases.as_bytes();
        let starts_qu = bytes.first() == Some(&b'q') && bytes.get(1) == Some(&b'u');
        let starts_gi = bytes.first() == Some(&b'g') && bytes.get(1) == Some(&b'i');
        if self.len() > 2 && (starts_qu || starts_gi) && onset_end < 2 {
            onset_end = 2;
        }

        let onset: String = self
            .letters
            .iter()
            .take(onset_end)
            .map(|l| compose(*l, Tone::None).unwrap_or(l.base))
            .collect();
        let nucleus: String = self
            .letters
            .iter()
            .skip(onset_end)
            .take(last_vowel.saturating_add(1).saturating_sub(onset_end))
            .map(|l| compose(*l, Tone::None).unwrap_or(l.base))
            .collect();
        let coda: String = self
            .letters
            .iter()
            .skip(last_vowel.saturating_add(1))
            .map(|l| compose(*l, Tone::None).unwrap_or(l.base))
            .collect();

        if !ONSETS.contains(&onset.as_str()) || !CODAS.contains(&coda.as_str()) {
            return false;
        }
        if !NUCLEI.contains(&nucleus.as_str()) {
            return false;
        }
        if nucleus.chars().count() > 3 {
            return false;
        }
        let first_nucleus = match nucleus.chars().next() {
            Some(c) => c,
            None => return false,
        };
        let front = matches!(first_nucleus, 'e' | 'ê' | 'i' | 'y');
        let back = matches!(first_nucleus, 'a' | 'ă' | 'â' | 'o' | 'ô' | 'ơ' | 'u' | 'ư');
        match onset.as_str() {
            "q" => false,
            "c" => back,
            "k" => front,
            "g" => (front && first_nucleus == 'i') || !front,
            "gh" => front,
            "ng" => !front,
            "ngh" => front,
            _ => true,
        }
    }
}

/// Legal onsets, including the empty onset. `q` is absent on purpose: it only
/// occurs as `qu`, which is listed.
const ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh",
    "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x",
];

/// Legal codas, including the empty coda.
const CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Legal nuclei of one to three vowels.
const NUCLEI: &[&str] = &[
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", "ai", "ao", "au", "ay", "âu", "ây",
    "eo", "êu", "ia", "iê", "iu", "oa", "oă", "oe", "oi", "ôi", "ơi", "oo", "ua", "uâ", "uê", "ui",
    "uô", "uơ", "uy", "ưa", "ưi", "ưu", "ươ", "yê", "iêu", "oai", "oay", "oeo", "uây", "uôi",
    "uya", "uyê", "uyu", "ươi", "ươu", "yêu", "uynh", "uych", "oang", "oăng", "oanh", "uênh",
    "uyn", "uyt", "oach", "oam", "oap", "oong", "ooc",
];

#[cfg(test)]
mod tests {
    use super::{ToneStyle, Word};
    use crate::letter::{decompose, Shape};
    use crate::tone::Tone;

    const P: Shape = Shape::Plain;

    fn render(letters: &[(char, Shape)], tone: Tone, style: ToneStyle) -> String {
        let mut w = Word::new();
        for (base, shape) in letters {
            assert!(w.push_shaped(*base, *shape));
        }
        w.set_tone(tone);
        w.render(style)
    }

    #[test]
    fn simple_tone_placement() {
        // Open `oa`: old style puts the tone on o, new style on a.
        let letters = [('h', P), ('o', P), ('a', P)];
        assert_eq!(render(&letters, Tone::Grave, ToneStyle::Old), "hòa");
        assert_eq!(render(&letters, Tone::Grave, ToneStyle::New), "hoà");
        let letters = [('k', P), ('h', P), ('o', P), ('e', P)];
        assert_eq!(render(&letters, Tone::Hook, ToneStyle::Old), "khỏe");
        assert_eq!(render(&letters, Tone::Hook, ToneStyle::New), "khoẻ");
        let letters = [('t', P), ('h', P), ('u', P), ('y', P)];
        assert_eq!(render(&letters, Tone::Hook, ToneStyle::Old), "thủy");
        assert_eq!(render(&letters, Tone::Hook, ToneStyle::New), "thuỷ");
    }

    #[test]
    fn tone_goes_to_shaped_vowel() {
        let letters = [
            ('d', Shape::Stroke),
            ('u', Shape::Horn),
            ('o', Shape::Horn),
            ('c', P),
        ];
        assert_eq!(render(&letters, Tone::Dot, ToneStyle::Old), "được");
        let letters = [('v', P), ('i', P), ('e', Shape::Circumflex), ('t', P)];
        assert_eq!(render(&letters, Tone::Dot, ToneStyle::Old), "việt");
    }

    #[test]
    fn coda_pulls_tone_to_last_vowel() {
        let letters = [('o', P), ('a', P), ('n', P)];
        assert_eq!(render(&letters, Tone::Acute, ToneStyle::Old), "oán");
        let letters = [
            ('t', P),
            ('u', P),
            ('y', P),
            ('e', Shape::Circumflex),
            ('n', P),
        ];
        assert_eq!(render(&letters, Tone::Tilde, ToneStyle::Old), "tuyễn");
    }

    #[test]
    fn coda_tone_follows_the_spelled_vowel() {
        // `uo` plus a coda: the tone goes on the last vowel as spelled. Only
        // the shaped `ô` (typed `oo`) makes `muộn`; a plain `o` gives `muọn`.
        let plain = [('m', P), ('u', P), ('o', P), ('n', P)];
        assert_eq!(render(&plain, Tone::Dot, ToneStyle::Old), "muọn");
        let shaped = [('m', P), ('u', P), ('o', Shape::Circumflex), ('n', P)];
        assert_eq!(render(&shaped, Tone::Dot, ToneStyle::Old), "muộn");
        // `ươ` (typed `uow`) shapes both vowels.
        let horn = [('m', P), ('u', Shape::Horn), ('o', Shape::Horn), ('n', P)];
        assert_eq!(render(&horn, Tone::Dot, ToneStyle::Old), "mượn");
    }

    #[test]
    fn gi_and_qu_are_onsets() {
        let letters = [('g', P), ('i', P), ('a', P)];
        assert_eq!(render(&letters, Tone::Grave, ToneStyle::Old), "già");
        let letters = [('q', P), ('u', P), ('y', P)];
        assert_eq!(render(&letters, Tone::Acute, ToneStyle::Old), "quý");
        let letters = [('g', P), ('i', P)];
        assert_eq!(render(&letters, Tone::Grave, ToneStyle::Old), "gì");
    }

    #[test]
    fn a_lone_onset_vowel_keeps_the_tone() {
        // `qu` alone has one vowel: the `u` is not an onset yet.
        let letters = [('q', P), ('u', P)];
        assert_eq!(render(&letters, Tone::Acute, ToneStyle::Old), "qú");
    }

    #[test]
    fn triphthong_takes_middle_vowel() {
        let letters = [('o', P), ('a', P), ('i', P)];
        assert_eq!(render(&letters, Tone::Acute, ToneStyle::Old), "oái");
    }

    #[test]
    fn the_case_of_each_letter_is_kept() {
        let mut w = Word::new();
        w.push_case('v', true);
        w.push_case('i', false);
        w.push_shaped_case('e', Shape::Circumflex, false);
        w.push_case('t', false);
        w.set_tone(Tone::Dot);
        assert_eq!(w.render(ToneStyle::Old), "Việt");
    }

    #[test]
    fn validates_common_syllables() {
        let good = [
            "việt",
            "nam",
            "hòa",
            "khỏe",
            "thủy",
            "nghiêng",
            "quyển",
            "giường",
            "chuyện",
            "oái",
        ];
        for s in good {
            let mut w = Word::new();
            let mut tone = Tone::None;
            for c in s.chars() {
                match decompose(c) {
                    Some((base, shape, t)) => {
                        if t != Tone::None {
                            tone = t;
                        }
                        assert!(w.push_shaped(base, shape), "letter {c} of {s}");
                    }
                    None => w.push(c),
                }
            }
            w.set_tone(tone);
            assert!(w.is_valid_syllable(), "{s} should be valid");
        }
    }

    #[test]
    fn rejects_impossible_syllables() {
        let bad = ["ce", "ka", "ngha", "qe", "viet", "aa"];
        for s in bad {
            let mut w = Word::new();
            for c in s.chars() {
                w.push(c);
            }
            assert!(!w.is_valid_syllable(), "{s} should be invalid");
        }
    }
}
