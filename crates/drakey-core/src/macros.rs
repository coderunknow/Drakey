//! Text expansions (F-28): a word typed as exactly a macro's key is replaced by
//! the macro's text when the word ends.
//!
//! A key is matched against the keys the user typed, not against the composed
//! word, so a method's rules never change which macro fires. A key is only
//! letters, so a digit that a method uses as a modifier (VNI) is never part of a
//! key. Matching is case-sensitive: `vn` and `VN` are different macros.

use std::collections::BTreeMap;
use std::fmt;

/// The longest key, in letters.
pub const MAX_KEY_LEN: usize = 16;

/// The longest expansion, in characters.
pub const MAX_TEXT_LEN: usize = 256;

/// Why a macro table was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroError {
    /// The key is empty, longer than [`MAX_KEY_LEN`], or not all ASCII letters.
    Key {
        /// The offending key.
        key: String,
    },
    /// The text is empty, longer than [`MAX_TEXT_LEN`], or has a control character.
    Text {
        /// The key of the entry.
        key: String,
    },
    /// Two entries have the same key.
    Duplicate {
        /// The repeated key.
        key: String,
    },
}

impl fmt::Display for MacroError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MacroError::Key { key } => write!(
                f,
                "macro key {key:?}: a key is 1 to {MAX_KEY_LEN} ASCII letters"
            ),
            MacroError::Text { key } => write!(
                f,
                "macro {key:?}: text is 1 to {MAX_TEXT_LEN} characters, no control"
            ),
            MacroError::Duplicate { key } => write!(f, "macro key {key:?} is defined twice"),
        }
    }
}

impl std::error::Error for MacroError {}

/// A validated table of text expansions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Macros {
    entries: BTreeMap<String, String>,
}

impl Macros {
    /// Validates `entries` (key, text) and builds the table.
    ///
    /// # Errors
    ///
    /// Returns the first invalid entry: a key that is not 1 to 16 ASCII
    /// letters, a text that is empty, too long or has a control character, or a
    /// key that is already defined.
    pub fn new(entries: Vec<(String, String)>) -> Result<Self, MacroError> {
        let mut table = BTreeMap::new();
        for (key, text) in entries {
            if !valid_key(&key) {
                return Err(MacroError::Key { key });
            }
            if !valid_text(&text) {
                return Err(MacroError::Text { key });
            }
            if table.contains_key(&key) {
                return Err(MacroError::Duplicate { key });
            }
            table.insert(key, text);
        }
        Ok(Macros { entries: table })
    }

    /// The text of the macro whose key is exactly `typed`, if there is one.
    #[must_use]
    pub fn lookup(&self, typed: &str) -> Option<&str> {
        self.entries.get(typed).map(String::as_str)
    }

    /// The number of macros.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when there are no macros.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_LEN && key.chars().all(|c| c.is_ascii_alphabetic())
}

fn valid_text(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= MAX_TEXT_LEN && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::{MacroError, Macros, MAX_KEY_LEN, MAX_TEXT_LEN};

    fn entry(key: &str, text: &str) -> (String, String) {
        (key.to_string(), text.to_string())
    }

    #[test]
    fn a_valid_table_looks_up_its_keys_exactly() {
        let macros = Macros::new(vec![entry("vn", "Việt Nam"), entry("hn", "Hà Nội")]).expect("ok");
        assert_eq!(macros.len(), 2);
        assert_eq!(macros.lookup("vn"), Some("Việt Nam"));
        assert_eq!(macros.lookup("VN"), None, "matching is case-sensitive");
        assert_eq!(macros.lookup("v"), None, "a prefix is not a match");
        assert_eq!(macros.lookup("vnx"), None);
    }

    #[test]
    fn the_empty_table_is_valid_and_matches_nothing() {
        let macros = Macros::new(Vec::new()).expect("ok");
        assert!(macros.is_empty());
        assert_eq!(macros.lookup("vn"), None);
    }

    #[test]
    fn a_key_must_be_one_to_sixteen_ascii_letters() {
        for bad in ["", "v n", "v1", "vn-", "á", "a\\"] {
            assert_eq!(
                Macros::new(vec![entry(bad, "x")]),
                Err(MacroError::Key {
                    key: bad.to_string()
                }),
                "key {bad:?}"
            );
        }
        let longest = "a".repeat(MAX_KEY_LEN);
        assert!(Macros::new(vec![entry(&longest, "x")]).is_ok());
        let too_long = "a".repeat(MAX_KEY_LEN + 1);
        assert!(matches!(
            Macros::new(vec![entry(&too_long, "x")]),
            Err(MacroError::Key { .. })
        ));
    }

    #[test]
    fn a_text_must_be_non_empty_bounded_and_printable() {
        assert!(matches!(
            Macros::new(vec![entry("vn", "")]),
            Err(MacroError::Text { .. })
        ));
        assert!(matches!(
            Macros::new(vec![entry("vn", "a\nb")]),
            Err(MacroError::Text { .. })
        ));
        assert!(matches!(
            Macros::new(vec![entry("vn", "a\u{7}")]),
            Err(MacroError::Text { .. })
        ));
        let at_limit = "x".repeat(MAX_TEXT_LEN);
        assert!(Macros::new(vec![entry("vn", &at_limit)]).is_ok());
        let over = "x".repeat(MAX_TEXT_LEN + 1);
        assert!(matches!(
            Macros::new(vec![entry("vn", &over)]),
            Err(MacroError::Text { .. })
        ));
    }

    #[test]
    fn a_repeated_key_is_refused_with_its_name() {
        assert_eq!(
            Macros::new(vec![entry("vn", "a"), entry("vn", "b")]),
            Err(MacroError::Duplicate {
                key: "vn".to_string()
            })
        );
    }
}
