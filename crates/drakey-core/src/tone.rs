//! Tone marks used by Vietnamese orthography.

/// A Vietnamese tone mark.
///
/// The discriminants are used as indices into the composition tables in
/// [`crate::letter`], so they must stay contiguous and start at zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Tone {
    #[default]
    None = 0,
    /// Dấu sắc, U+0301.
    Acute = 1,
    /// Dấu huyền, U+0300.
    Grave = 2,
    /// Dấu hỏi, U+0309.
    Hook = 3,
    /// Dấu ngã, U+0303.
    Tilde = 4,
    /// Dấu nặng, U+0323.
    Dot = 5,
}

impl Tone {
    /// Number of tone values, used to size tables.
    pub const COUNT: usize = 6;

    /// Index into a `[char; Tone::COUNT]` row.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Combining mark for this tone (empty for [`Tone::None`]).
    #[must_use]
    pub const fn combining(self) -> &'static str {
        match self {
            Tone::None => "",
            Tone::Acute => "\u{0301}",
            Tone::Grave => "\u{0300}",
            Tone::Hook => "\u{0309}",
            Tone::Tilde => "\u{0303}",
            Tone::Dot => "\u{0323}",
        }
    }

    /// Short ASCII name, used by the CLI and transcripts.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Tone::None => "none",
            Tone::Acute => "acute",
            Tone::Grave => "grave",
            Tone::Hook => "hook",
            Tone::Tilde => "tilde",
            Tone::Dot => "dot",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tone;

    #[test]
    fn indices_are_contiguous() {
        let all = [
            Tone::None,
            Tone::Acute,
            Tone::Grave,
            Tone::Hook,
            Tone::Tilde,
            Tone::Dot,
        ];
        for (i, t) in all.iter().enumerate() {
            assert_eq!(t.index(), i);
        }
    }
}
