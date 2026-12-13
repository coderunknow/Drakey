//! Vietnamese input engine core.
//!
//! The crate is dependency-free and `unsafe`-free by policy (see
//! `docs/planning/05-architecture.md`). All public API is pure: a key sequence
//! plus configuration in, a deterministic [`Action`] out.

#![forbid(unsafe_code)]

/// ABI/format version reported to adapters.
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
