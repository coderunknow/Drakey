//! The composition engine: raw keystrokes in, deterministic replacement out.
//!
//! Design invariant: the rendered text is a pure function of the raw key
//! history, so [`Engine::backspace`] is exact (pop a key, re-render) and the
//! engine can never drift from what the user typed.

use crate::method::{self, Method, Outcome};
use crate::spec::{self, MethodSpec};
use crate::syllable::{ToneStyle, Word};

/// Runtime options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Active input method.
    pub method: Method,
    /// Tone placement convention.
    pub tone_style: ToneStyle,
    /// When false the engine passes every key through untouched.
    pub enabled: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            method: Method::Telex,
            tone_style: ToneStyle::Old,
            enabled: true,
        }
    }
}

/// What the host should do with a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// The host handles the key itself (word boundary, disabled, no state).
    PassThrough,
    /// Replace `before` characters immediately before the caret with `text`.
    ///
    /// `before` counts Unicode scalar values; adapters convert to their own
    /// units (UTF-16 for TSF). `before + text` may be empty to delete.
    Replace {
        /// Number of characters to delete before the caret.
        before: usize,
        /// Text to insert; empty means deletion only.
        text: String,
    },
}

impl Action {
    /// Convenience predicate for adapters.
    #[must_use]
    pub fn is_pass_through(&self) -> bool {
        matches!(self, Action::PassThrough)
    }
}

/// One key in the pending word.
///
/// `literal` records whether the key was consumed as a modifier. Modifiers are
/// stored lowercased and never influence capitalisation; literal letters keep
/// the case the user typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    /// Effective character used when replaying the word (always lowercase for
    /// letters).
    ch: char,
    /// Character exactly as typed, used to restore the raw keystrokes.
    typed: char,
    literal: bool,
    /// The key was escaped by the method's escape character (VIQR `\`) and is
    /// inserted without consulting the method.
    escaped: bool,
}

/// Composition state for one text field.
///
/// The engine is not `Sync` by design: one instance per focused field, owned by
/// the adapter's UI thread (documented in `05-architecture.md` §9).
#[derive(Debug, Clone, Default)]
pub struct Engine {
    raw: Vec<Key>,
    shown: String,
    options: Options,
    /// When set, rules come from data instead of the compiled-in method.
    spec: Option<&'static MethodSpec>,
    /// A `\` was typed in VIQR and the next key must be literal.
    pending_escape: bool,
}

impl Engine {
    /// Create an engine with `options`.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Engine {
            raw: Vec::new(),
            shown: String::new(),
            options,
            spec: None,
            pending_escape: false,
        }
    }

    /// Create an engine whose rules come from `spec` (methods as data).
    ///
    /// The built-in methods are available as [`Method::spec`]; the TOML loader
    /// will pass a leaked or `'static` [`MethodSpec`] here.
    #[must_use]
    pub fn from_spec(spec: &'static MethodSpec, tone_style: ToneStyle) -> Self {
        Engine {
            raw: Vec::new(),
            shown: String::new(),
            options: Options {
                tone_style,
                ..Options::default()
            },
            spec: Some(spec),
            pending_escape: false,
        }
    }

    fn is_viqr(&self) -> bool {
        match self.spec {
            Some(spec) => spec.id == Method::Viqr.id(),
            None => self.options.method == Method::Viqr,
        }
    }

    fn apply_key(&self, word: &mut Word, ch: char) -> Outcome {
        match self.spec {
            Some(spec) => spec::interpret(word, ch, spec),
            None => method::apply(word, ch, self.options.method),
        }
    }

    /// Current options.
    #[must_use]
    pub fn options(&self) -> Options {
        self.options
    }

    /// Replace options; the pending word is re-rendered on the next key.
    pub fn set_options(&mut self, options: Options) {
        self.options = options;
    }

    /// Change the tone-placement style, re-rendering the pending word now.
    ///
    /// Adapters call this when the user edits settings while a word is open;
    /// with no pending word the returned action is an empty edit.
    pub fn set_tone_style(&mut self, style: ToneStyle) -> Action {
        self.options.tone_style = style;
        self.emit()
    }

    /// Enable or disable transformation without losing configuration.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.options.enabled = enabled;
    }

    /// True while a word is being composed.
    #[must_use]
    pub fn is_composing(&self) -> bool {
        !self.raw.is_empty() || self.pending_escape
    }

    /// Raw keys typed for the pending word, modifiers included.
    #[must_use]
    pub fn raw_keys(&self) -> String {
        let mut keys: String = self.raw.iter().map(|key| key.typed).collect();
        if self.pending_escape {
            keys.push('\\');
        }
        keys
    }

    /// Current rendering of the pending word.
    #[must_use]
    pub fn text(&self) -> String {
        self.render()
    }

    /// Offer a printable key to the engine.
    pub fn key(&mut self, ch: char) -> Action {
        if !self.options.enabled {
            self.close();
            return Action::PassThrough;
        }
        if self.is_viqr() && ch == '\\' && self.pending_escape {
            // A doubled escape char types one literal backslash, which is
            // punctuation: the word ends, as for any other literal.
            self.pending_escape = false;
            self.close();
            return Action::PassThrough;
        }
        if self.is_viqr() && ch == '\\' {
            self.pending_escape = true;
            // Nothing visible changes yet, so the emitted edit is empty and
            // hosts treat it as a no-op.
            return self.emit();
        }
        if self.pending_escape {
            self.pending_escape = false;
            let key = Key {
                ch: ch.to_ascii_lowercase(),
                typed: ch,
                literal: true,
                escaped: true,
            };
            let mut word = self.build();
            word.push(key.ch);
            self.raw.push(key);
            return self.emit_word(word);
        }
        if ch.is_ascii_alphabetic() {
            let mut word = self.build();
            let applied = self.apply_key(&mut word, ch) == Outcome::Applied;
            let key = Key {
                ch: ch.to_ascii_lowercase(),
                typed: ch,
                literal: !applied,
                escaped: false,
            };
            if !applied {
                word.push(key.ch);
            }
            self.raw.push(key);
            return self.emit_word(word);
        }
        // Non-letter keys may still be method modifiers (digits in VNI,
        // punctuation in VIQR).
        let mut word = self.build();
        if self.apply_key(&mut word, ch) == Outcome::Applied {
            self.raw.push(Key {
                ch,
                typed: ch,
                literal: false,
                escaped: false,
            });
            return self.emit_word(word);
        }
        // Anything else ends the word; the host inserts the character itself.
        self.close();
        Action::PassThrough
    }

    /// Delete one typed key from the pending word, re-rendering the rest.
    pub fn backspace(&mut self) -> Action {
        if !self.options.enabled {
            self.close();
            return Action::PassThrough;
        }
        if self.pending_escape {
            // The escape key is buffered until its literal partner arrives; it
            // must not make backspace eat the preceding visible character.
            self.pending_escape = false;
            return Action::Replace {
                before: 0,
                text: String::new(),
            };
        }
        if self.raw.pop().is_none() {
            return Action::PassThrough;
        }
        if self.raw.is_empty() {
            let before = self.shown.chars().count();
            self.shown.clear();
            return Action::Replace {
                before,
                text: String::new(),
            };
        }
        self.emit()
    }

    /// Abandon composition and restore the literal keystrokes.
    pub fn escape(&mut self) -> Action {
        if !self.options.enabled {
            self.close();
            return Action::PassThrough;
        }
        if self.raw.is_empty() && !self.pending_escape {
            return Action::PassThrough;
        }
        let mut literal: String = self.raw.iter().map(|key| key.typed).collect();
        if self.pending_escape {
            literal.push('\\');
        }
        self.pending_escape = false;
        let before = self.shown.chars().count();
        self.raw.clear();
        self.shown.clear();
        Action::Replace {
            before,
            text: literal,
        }
    }

    /// Forget the pending word (focus change, host reset).
    pub fn reset(&mut self) {
        self.close();
    }

    fn close(&mut self) {
        self.raw.clear();
        self.shown.clear();
        self.pending_escape = false;
    }

    /// Replay the raw history into a word. Pure and order-preserving.
    fn build(&self) -> Word {
        let mut word = Word::new();
        for key in &self.raw {
            if key.escaped {
                word.push(key.ch);
                continue;
            }
            if self.apply_key(&mut word, key.ch) == Outcome::Literal && key.ch.is_ascii_alphabetic()
            {
                word.push(key.ch.to_ascii_lowercase());
            }
        }
        word
    }

    fn render(&self) -> String {
        let rendered = self.build().render(self.options.tone_style);
        apply_case(&self.raw, rendered)
    }

    /// Emit the smallest edit that turns the previous rendering into the new
    /// one: keep the common prefix, replace the rest. Fewer edits mean less
    /// redraw and fewer undo entries in the host application.
    fn emit(&mut self) -> Action {
        let word = self.build();
        self.emit_word(word)
    }

    /// Emit from a word already replayed and updated for the newest key.
    fn emit_word(&mut self, word: Word) -> Action {
        let rendered = word.render(self.options.tone_style);
        let text = apply_case(&self.raw, rendered);
        let prefix = common_prefix_chars(&self.shown, &text);
        let before = self.shown.chars().count().saturating_sub(prefix);
        let insert: String = text.chars().skip(prefix).collect();
        self.shown = text;
        Action::Replace {
            before,
            text: insert,
        }
    }
}

/// Number of leading characters two strings share.
fn common_prefix_chars(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// Copy the user's capitalisation onto the rendered word.
///
/// Rules: no capitals → lowercase; all capitals (2+ letters) → uppercase;
/// first letter capitalised → capitalise the first rendered character;
/// otherwise leave it alone. Vietnamese uppercase is character-wise, so this is
/// safe across the repertoire.
fn apply_case(raw: &[Key], text: String) -> String {
    let mut letters = raw
        .iter()
        .filter(|key| key.literal && key.typed.is_ascii_alphabetic())
        .map(|key| key.typed);
    let first_is_upper = match letters.next() {
        Some(first) => first.is_ascii_uppercase(),
        None => return text,
    };
    let mut count = 1;
    let mut has_upper = first_is_upper;
    let mut all_upper = first_is_upper;
    for letter in letters {
        count += 1;
        let is_upper = letter.is_ascii_uppercase();
        has_upper |= is_upper;
        all_upper &= is_upper;
    }
    if !has_upper {
        return text;
    }
    if all_upper && count > 1 {
        return text.to_uppercase();
    }
    if !first_is_upper {
        return text;
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(chars.as_str());
            out
        }
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Engine, Options};
    use crate::method::Method;
    use crate::syllable::ToneStyle;

    fn engine(method: Method) -> Engine {
        Engine::new(Options {
            method,
            ..Options::default()
        })
    }

    /// Minimal host model: applies actions to a text buffer.
    fn type_keys(engine: &mut Engine, keys: &str) -> String {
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
    fn types_a_sentence_word_by_word() {
        let mut e = engine(Method::Telex);
        let mut buffer = String::new();
        for word in ["vieejt", "nam", "hoaf"] {
            let typed = type_keys(&mut e, word);
            buffer.push_str(&typed);
            assert!(e.key(' ').is_pass_through());
            buffer.push(' ');
        }
        assert_eq!(buffer.trim_end(), "việt nam hòa");
    }

    #[test]
    fn backspace_rewinds_the_word_exactly() {
        let mut e = engine(Method::Telex);
        let mut buffer = type_keys(&mut e, "vieejt");
        assert_eq!(buffer, "việt");
        for _ in 0..6 {
            if let Action::Replace { before, text } = e.backspace() {
                let keep = buffer.chars().count().saturating_sub(before);
                buffer = buffer.chars().take(keep).collect();
                buffer.push_str(&text);
            }
        }
        assert_eq!(buffer, "");
        assert!(!e.is_composing());
    }

    #[test]
    fn viqr_escape_makes_the_next_key_literal() {
        let mut e = engine(Method::Viqr);
        // Without the escape, `d` after `d` would become `đ`.
        assert_eq!(type_keys(&mut e, "d\\d"), "dd");
        // The escape char is a control key, not a literal: the restored
        // keystrokes are the literal text itself.
        assert_eq!(e.raw_keys(), "dd");
        assert!(e.is_composing());
        let mut e = engine(Method::Viqr);
        assert_eq!(type_keys(&mut e, "a\\s"), "as");
    }

    #[test]
    fn viqr_pending_escape_is_not_lost_or_backspaced_as_a_word_key() {
        let mut e = engine(Method::Viqr);
        assert!(matches!(e.key('\\'), Action::Replace { before: 0, .. }));
        assert_eq!(e.raw_keys(), "\\");
        assert!(e.is_composing());
        assert_eq!(
            e.escape(),
            Action::Replace {
                before: 0,
                text: "\\".to_string(),
            }
        );

        let mut e = engine(Method::Viqr);
        assert_eq!(type_keys(&mut e, "d"), "d");
        let _ = e.key('\\');
        assert_eq!(
            e.backspace(),
            Action::Replace {
                before: 0,
                text: String::new()
            }
        );
        assert_eq!(e.raw_keys(), "d");
        assert_eq!(e.text(), "d");
    }

    #[test]
    fn disabled_engine_passes_pending_viqr_escape_control_keys_through() {
        let mut backspace_engine = engine(Method::Viqr);
        let _ = backspace_engine.key('\\');
        backspace_engine.set_enabled(false);
        assert_eq!(backspace_engine.backspace(), Action::PassThrough);
        assert!(!backspace_engine.is_composing());

        let mut escape_engine = engine(Method::Viqr);
        let _ = escape_engine.key('\\');
        escape_engine.set_enabled(false);
        assert_eq!(escape_engine.escape(), Action::PassThrough);
        assert!(!escape_engine.is_composing());
    }

    #[test]
    fn escape_preserves_the_typed_case() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "VIEEJT"), "VIỆT");
        assert_eq!(
            e.escape(),
            Action::Replace {
                before: 4,
                text: "VIEEJT".to_string(),
            }
        );
        assert!(!e.is_composing());
        assert_eq!(e.text(), "");
    }

    #[test]
    fn escape_restores_typed_keys() {
        let mut e = engine(Method::Telex);
        let mut buffer = type_keys(&mut e, "vieejt");
        assert_eq!(buffer, "việt");
        if let Action::Replace { before, text } = e.escape() {
            let keep = buffer.chars().count().saturating_sub(before);
            buffer = buffer.chars().take(keep).collect();
            buffer.push_str(&text);
        }
        assert_eq!(buffer, "vieejt");
        assert!(!e.is_composing());
    }

    #[test]
    fn disabled_engine_passes_everything_through() {
        let mut e = engine(Method::Telex);
        e.set_enabled(false);
        for ch in "vieejt".chars() {
            assert!(e.key(ch).is_pass_through());
        }
        assert_eq!(e.text(), "");
    }

    #[test]
    fn word_boundary_resets_state() {
        let mut e = engine(Method::Telex);
        let text = type_keys(&mut e, "as");
        assert_eq!(text, "á");
        assert!(e.key(' ').is_pass_through());
        assert!(!e.is_composing());
        assert_eq!(type_keys(&mut e, "as"), "á");
    }

    #[test]
    fn modifiers_do_not_change_capitalisation() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "aS"), "á");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "bS"), "bs");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Ban"), "Ban");
    }

    #[test]
    fn capitals_are_preserved() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Vieejt"), "Việt");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "VIEEJT"), "VIỆT");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "vIeEjT"), "việt");
    }

    #[test]
    fn tone_style_can_change_mid_word() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "hoaf"), "hòa");
        assert_eq!(
            e.set_tone_style(ToneStyle::New),
            Action::Replace {
                before: 2,
                text: "oà".to_string(),
            }
        );
        assert_eq!(e.text(), "hoà");
        assert_eq!(
            e.set_tone_style(ToneStyle::Old),
            Action::Replace {
                before: 2,
                text: "òa".to_string(),
            }
        );
    }

    #[test]
    fn new_tone_style_changes_only_open_oa_oe_uy() {
        let mut e = Engine::new(Options {
            tone_style: ToneStyle::New,
            ..Options::default()
        });
        assert_eq!(type_keys(&mut e, "hoaf"), "hoà");
        let mut e = Engine::new(Options {
            tone_style: ToneStyle::New,
            ..Options::default()
        });
        assert_eq!(type_keys(&mut e, "oanf"), "oàn");
    }

    #[test]
    fn incremental_emission_matches_canonical_replay_after_every_key() {
        for method in [
            Method::Telex,
            Method::SimpleTelex,
            Method::Vni,
            Method::Viqr,
        ] {
            let mut e = engine(method);
            let mut host = String::new();
            for ch in "vieejtdduowngf".chars() {
                match e.key(ch) {
                    Action::PassThrough => host.push(ch),
                    Action::Replace { before, text } => {
                        let keep = host.chars().count().saturating_sub(before);
                        host = host.chars().take(keep).collect();
                        host.push_str(&text);
                    }
                }
                assert_eq!(host, e.text(), "{method:?} after {ch:?}");
            }
        }
    }

    #[test]
    fn deterministic_across_runs() {
        let mut first = engine(Method::Telex);
        let mut second = engine(Method::Telex);
        let text = type_keys(&mut first, "nghieengs");
        assert_eq!(text, type_keys(&mut second, "nghieengs"));
    }
}
