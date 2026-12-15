//! Vietnamese input engine core.
//!
//! Dependency-free, `unsafe`-free and deterministic. A key sequence plus
//! options go in; an [`Action`] comes out. The crate has no I/O, no globals and
//! no clock, so it can be replayed byte-for-byte in tests and fuzzing.
//!
//! Architecture: `docs/planning/05-architecture.md`.
//! Engine rules: `docs/planning/07-spec-engine.md`.
//! Method tables: `docs/planning/08-spec-methods.md`.

#![forbid(unsafe_code)]

pub mod condition;
pub mod engine;
pub mod letter;
pub mod macros;
pub mod method;
pub mod spec;
pub mod syllable;
pub mod tone;
pub mod unicode;

pub use condition::{Condition, Position};
pub use engine::{Action, Engine, Options, DEFAULT_MAX_TOKEN_CHARS};
pub use letter::{compose, decompose, is_vowel_base, Letter, Shape};
pub use macros::{MacroError, Macros, MAX_KEY_LEN, MAX_TEXT_LEN};
pub use method::Method;
pub use spec::{MethodSpec, Rule};
pub use syllable::{ToneStyle, Word};
pub use tone::Tone;
pub use unicode::{to_nfc, to_nfd, UnicodeForm};

/// Crate version, mirrored by the FFI `drakey_abi_version` major check.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the crate version.
#[must_use]
pub fn version() -> &'static str {
    VERSION
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_not_empty() {
        assert!(!super::version().is_empty());
    }
}
