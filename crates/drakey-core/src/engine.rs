//! The composition engine: raw keystrokes in, deterministic replacement out.
//!
//! Design invariant: the rendered text is a pure function of the raw key
//! history, so [`Engine::backspace`] is exact (pop a key and re-render) and the
//! engine can never drift from what the user typed.
//!
//! The history is the source of truth, but the engine also keeps the composed
//! word in memory and updates it incrementally, so a keystroke costs one rule
//! evaluation instead of a full replay. `Engine::rebuild` recomputes the word
//! from the history after a backspace, and a property test asserts that the
//! two paths always agree.

use crate::macros::Macros;
use crate::method::{self, Method, Outcome};
use crate::spec::{self, MethodSpec};
use crate::syllable::{ToneStyle, Word};
use crate::unicode::UnicodeForm;

/// Default limit on the number of raw keys in one token.
///
/// The limit bounds the work per keystroke and the memory a hostile key
/// stream can pin (`docs/planning/07-spec-engine.md` §17).
pub const DEFAULT_MAX_TOKEN_CHARS: usize = 32;

/// Runtime options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Active input method.
    pub method: Method,
    /// Tone placement convention.
    pub tone_style: ToneStyle,
    /// When false the engine passes every key through untouched.
    pub enabled: bool,
    /// Maximum number of raw keys in one token.
    ///
    /// When the limit is reached the token is committed and the next key
    /// starts a new one, so no key is ever lost.
    pub max_token_chars: usize,
    /// The Unicode form of the composed text.
    ///
    /// NFC (precomposed) is the default; NFD writes the base letter and the
    /// combining marks separately for the tools that expect it.
    pub unicode: UnicodeForm,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            method: Method::Telex,
            tone_style: ToneStyle::Old,
            enabled: true,
            max_token_chars: DEFAULT_MAX_TOKEN_CHARS,
            unicode: UnicodeForm::Nfc,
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
/// `ch` is the effective character (lowercase for letters) and `typed` is the
/// character exactly as typed; the case of `typed` decides the case of the
/// letter the key produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    /// Effective character used when replaying the word (lowercase letters).
    ch: char,
    /// Character exactly as typed, used to restore the raw keystrokes.
    typed: char,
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
    /// The composed word, kept in sync with `raw`.
    word: Word,
    options: Options,
    /// When set, rules come from data instead of the compiled-in method.
    ///
    /// The spec is owned, so a method that was loaded from a file at run time
    /// needs no `'static` lifetime and nothing is leaked.
    spec: Option<MethodSpec>,
    /// A `\` was typed in VIQR and the next key must be literal.
    pending_escape: bool,
    /// Text expansions, applied when a word ends.
    macros: Macros,
}

impl Engine {
    /// Create an engine with `options`.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Engine {
            raw: Vec::new(),
            shown: String::new(),
            word: Word::new(),
            options,
            spec: None,
            pending_escape: false,
            macros: Macros::default(),
        }
    }

    /// Create an engine whose rules come from `spec` (methods as data).
    ///
    /// The built-in methods are available as [`Method::spec`]; the method
    /// loader passes the spec it read from a file. The spec is copied into the
    /// engine, so the caller may drop it. The options are the ones of the
    /// engine, so a method file and a configuration file combine.
    #[must_use]
    pub fn from_spec(spec: &MethodSpec, options: Options) -> Self {
        Engine {
            raw: Vec::new(),
            shown: String::new(),
            word: Word::new(),
            options,
            spec: Some(spec.clone()),
            pending_escape: false,
            macros: Macros::default(),
        }
    }

    /// Replaces the text expansions. They apply to words typed from now on.
    pub fn set_macros(&mut self, macros: Macros) {
        self.macros = macros;
    }

    /// The text expansions in use.
    #[must_use]
    pub fn macros(&self) -> &Macros {
        &self.macros
    }

    /// The key that makes the next key literal, if this method has one.
    ///
    /// The escape character is part of the method data, so a method loaded
    /// from a file can define its own; VIQR is the built-in that has one.
    /// True when offering `ch` would first close the open word because it is
    /// full (`max_token_chars` keys). The word is then gone from the engine
    /// without a `PassThrough`, so an adapter that shows the word in a preedit
    /// must commit it before the key; the session does that. An escaped
    /// literal rolls over like any other key; the escape character itself
    /// does not, since it only sets the escape.
    #[must_use]
    pub fn would_roll_over(&self, ch: char) -> bool {
        self.options.enabled
            && self.escape_char() != Some(ch)
            && self.raw.len() >= self.options.max_token_chars
    }

    fn escape_char(&self) -> Option<char> {
        match &self.spec {
            Some(spec) => spec.escape_char,
            None if self.options.method == Method::Viqr => Some('\\'),
            None => None,
        }
    }

    /// Current options.
    #[must_use]
    pub fn options(&self) -> Options {
        self.options
    }

    /// Replace options; the pending word is re-rendered on the next key.
    ///
    /// Changing the *method* commits the pending word under the old method and
    /// starts a new token, so a word is never re-interpreted by two methods
    /// (`docs/planning/07-spec-engine.md` §17).
    pub fn set_options(&mut self, options: Options) {
        // An unchanged call is a no-op: an open escape (VIQR `\`) survives a
        // rule update that changes nothing.
        if options == self.options {
            return;
        }
        let method_changed = options.method != self.options.method;
        self.options = options;
        self.pending_escape = false;
        if method_changed {
            self.close();
        }
    }

    /// Change the tone-placement style, re-rendering the pending word now.
    ///
    /// Adapters call this when the user edits settings while a word is open;
    /// with no pending word the returned action is an empty edit.
    pub fn set_tone_style(&mut self, style: ToneStyle) -> Action {
        self.options.tone_style = style;
        self.emit()
    }

    /// Change the Unicode form of the composed text, re-rendering the pending
    /// word now.
    ///
    /// The redraw replaces the whole word, because the number of characters
    /// changes with the form.
    pub fn set_unicode_form(&mut self, form: UnicodeForm) -> Action {
        self.options.unicode = form;
        self.emit()
    }

    /// Enable or disable transformation without losing configuration.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.options.enabled = enabled;
    }

    /// True while a word is being composed.
    #[must_use]
    pub fn is_composing(&self) -> bool {
        !self.raw.is_empty()
    }

    /// Raw keys typed for the pending word, modifiers included.
    #[must_use]
    pub fn raw_keys(&self) -> String {
        self.raw.iter().map(|key| key.typed).collect()
    }

    /// The keys of the open token exactly as they were typed, when that
    /// sequence can be typed again.
    ///
    /// `None` when an escaped key is part of the token or an escape is
    /// pending: the escape character is not in the text, so the sequence
    /// cannot be recovered from the text alone.
    #[must_use]
    pub fn exact_typed_keys(&self) -> Option<String> {
        if self.pending_escape || self.raw.iter().any(|key| key.escaped) {
            return None;
        }
        Some(self.raw_keys())
    }

    /// Current rendering of the pending word.
    #[must_use]
    pub fn text(&self) -> String {
        self.shown.clone()
    }

    /// Current rendering of the pending word, borrowed.
    ///
    /// The same text as [`Engine::text`], without the copy. Adapters that
    /// only look at the word (to draw it, to compare it) should use this
    /// one: the copy shows up in the per-keystroke cost.
    #[must_use]
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// Offer a printable key to the engine.
    pub fn key(&mut self, ch: char) -> Action {
        if !self.options.enabled {
            self.close();
            return Action::PassThrough;
        }
        if self.escape_char() == Some(ch) && self.pending_escape {
            // A doubled escape char types one literal backslash, which is
            // punctuation: the word ends, as for any other literal.
            self.pending_escape = false;
            self.close();
            return Action::PassThrough;
        }
        if self.escape_char() == Some(ch) {
            self.pending_escape = true;
            // Nothing visible changes yet, so the emitted edit is empty and
            // hosts treat it as a no-op.
            return self.emit();
        }
        if self.pending_escape {
            self.pending_escape = false;
            // The literal is bounded like any key: a full token is closed
            // first, so repeated escape pairs cannot grow the token.
            if self.raw.len() >= self.options.max_token_chars {
                self.close();
            }
            let escaped = Key {
                ch: ch.to_ascii_lowercase(),
                typed: ch,
                escaped: true,
            };
            self.raw.push(escaped);
            self.word.push_case(escaped.ch, ch.is_ascii_uppercase());
            return self.emit();
        }
        // A token is bounded: the word is committed and the next key starts a
        // new token, so a long stream of keys cannot grow the state without
        // limit and no key is lost.
        if self.raw.len() >= self.options.max_token_chars {
            self.close();
        }
        if ch.is_ascii_alphabetic() {
            let outcome = offer(self.spec.as_ref(), self.options.method, &mut self.word, ch);
            if outcome != Outcome::Applied {
                // The key is an ordinary letter, or it cancelled a modifier and
                // is emitted literally as well.
                self.word
                    .push_case(ch.to_ascii_lowercase(), ch.is_ascii_uppercase());
            }
            self.raw.push(Key {
                ch: ch.to_ascii_lowercase(),
                typed: ch,
                escaped: false,
            });
            return self.emit();
        }
        // Non-letter keys may still be method modifiers (digits in VNI,
        // punctuation in VIQR).
        let outcome = offer(self.spec.as_ref(), self.options.method, &mut self.word, ch);
        match outcome {
            Outcome::Applied => {
                self.raw.push(Key {
                    ch,
                    typed: ch,
                    escaped: false,
                });
                self.emit()
            }
            Outcome::Cancelled => {
                // The modifier was undone, so the word changed; the key is
                // emitted literally inside the word.
                self.word.push_case(ch, ch.is_ascii_uppercase());
                self.raw.push(Key {
                    ch,
                    typed: ch,
                    escaped: false,
                });
                self.emit()
            }
            Outcome::Literal => {
                // The word ends. A macro replaces the shown word and the key
                // is part of that same edit, so the host applies one change.
                if let Some(mut text) = self.expansion() {
                    let before = self.shown.chars().count();
                    text.push(ch);
                    self.close();
                    return Action::Replace { before, text };
                }
                // Anything else ends the word; the host inserts the character
                // itself.
                self.close();
                Action::PassThrough
            }
        }
    }

    /// Delete one typed key from the pending word, re-rendering the rest.
    ///
    /// A pending VIQR escape is cleared without eating a typed key: backspace
    /// after `a\` removes the escape, not the `a`. When the engine is disabled
    /// the key passes through and any open word is closed.
    pub fn backspace(&mut self) -> Action {
        if !self.options.enabled {
            self.close();
            return Action::PassThrough;
        }
        if self.pending_escape {
            // The buffered escape is not a typed key: dropping it must not
            // delete the character before the escape.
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
            self.word = Word::new();
            return Action::Replace {
                before,
                text: String::new(),
            };
        }
        self.rebuild();
        self.emit()
    }

    /// Abandon composition and restore the literal keystrokes.
    ///
    /// A pending VIQR escape is restored as a backslash so the restored
    /// keystrokes can be typed again. When the engine is disabled the key
    /// passes through and any open word is closed.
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
            self.pending_escape = false;
        }
        let before = self.shown.chars().count();
        self.raw.clear();
        self.shown.clear();
        self.word = Word::new();
        Action::Replace {
            before,
            text: literal,
        }
    }

    /// Forget the pending word (focus change, host reset).
    pub fn reset(&mut self) {
        self.close();
    }

    /// The text of the macro for the open word, if its typed keys are exactly a
    /// macro's key. An escaped key is never part of a macro key.
    fn expansion(&self) -> Option<String> {
        // With no table, or no key typed, nothing can expand. This runs at
        // every non-letter key, so it must cost nothing then: the typed keys
        // are not copied.
        if self.macros.is_empty() || self.raw.is_empty() {
            return None;
        }
        if self.raw.iter().any(|key| key.escaped) {
            return None;
        }
        let typed: String = self.raw.iter().map(|key| key.typed).collect();
        let text = self.macros.lookup(&typed)?;
        Some(match self.options.unicode {
            UnicodeForm::Nfc => text.to_string(),
            UnicodeForm::Nfd => crate::unicode::to_nfd(text),
        })
    }

    fn close(&mut self) {
        self.raw.clear();
        self.shown.clear();
        self.word = Word::new();
        self.pending_escape = false;
    }

    /// Recomputes the word from the raw history.
    ///
    /// Used after a backspace, where the incremental state cannot simply be
    /// undone. The result must equal the incrementally maintained word; a
    /// property test asserts that for every key sequence.
    fn rebuild(&mut self) {
        let mut word = Word::new();
        for key in &self.raw {
            if key.escaped {
                word.push_case(key.ch, key.typed.is_ascii_uppercase());
                continue;
            }
            let outcome = offer(
                self.spec.as_ref(),
                self.options.method,
                &mut word,
                key.typed,
            );
            if outcome != Outcome::Applied {
                word.push_case(key.ch, key.typed.is_ascii_uppercase());
            }
        }
        self.word = word;
    }

    /// Emit the smallest edit that turns the previous rendering into the new
    /// one: keep the common prefix, replace the rest. Fewer edits mean less
    /// redraw and fewer undo entries in the host application.
    fn emit(&mut self) -> Action {
        let text = self
            .word
            .render_form(self.options.tone_style, self.options.unicode);
        let prefix = crate::unicode::common_prefix_clusters(&self.shown, &text);
        let before = self.shown.chars().count().saturating_sub(prefix);
        let insert: String = text.chars().skip(prefix).collect();
        self.shown = text;
        Action::Replace {
            before,
            text: insert,
        }
    }
}

/// Offers a key to the method.
///
/// The word is only modified when the rule applies; `Outcome::Literal` means
/// the key is an ordinary letter and the caller decides what to do with it.
///
/// This is a free function so that the caller can hand in `&mut self.word`
/// without borrowing the engine twice.
fn offer(spec: Option<&MethodSpec>, builtin: Method, word: &mut Word, typed: char) -> Outcome {
    match spec {
        Some(spec) => spec::interpret(word, typed, spec),
        None => method::apply(word, typed, builtin),
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Engine, Options};
    use crate::method::Method;
    use crate::syllable::ToneStyle;
    use crate::unicode::UnicodeForm;

    fn macro_engine(method: Method, entries: &[(&str, &str)]) -> Engine {
        let mut e = engine(method);
        let owned = entries
            .iter()
            .map(|(key, text)| (key.to_string(), text.to_string()))
            .collect();
        e.set_macros(crate::Macros::new(owned).expect("valid macros"));
        e
    }

    #[test]
    fn a_macro_replaces_the_word_and_the_break_key_is_part_of_the_edit() {
        let mut e = macro_engine(Method::Telex, &[("vn", "Việt Nam")]);
        assert_eq!(type_keys(&mut e, "vn"), "vn");
        assert_eq!(
            e.key(' '),
            Action::Replace {
                before: 2,
                text: "Việt Nam ".to_string(),
            }
        );
        assert!(!e.is_composing());
    }

    #[test]
    fn a_macro_needs_the_whole_word_and_the_word_must_end() {
        let mut e = macro_engine(Method::Telex, &[("vn", "Việt Nam")]);
        // A longer word is not the key, so the break key is passed through.
        assert_eq!(type_keys(&mut e, "vnk"), "vnk");
        assert_eq!(e.key(' '), Action::PassThrough);
        // The key alone, with no word before the break, expands nothing.
        assert_eq!(e.key(' '), Action::PassThrough);
    }

    #[test]
    fn a_macro_key_takes_precedence_over_the_method_and_counts_the_shown_text() {
        // `dd` shows one letter (`đ`) in Telex; the macro replaces that one character.
        let mut e = macro_engine(Method::Telex, &[("dd", "Đồng"), ("aa", "A")]);
        assert_eq!(type_keys(&mut e, "dd"), "đ");
        assert_eq!(
            e.key(','),
            Action::Replace {
                before: 1,
                text: "Đồng,".to_string(),
            }
        );
        assert_eq!(type_keys(&mut e, "aa"), "â");
        assert_eq!(
            e.key(' '),
            Action::Replace {
                before: 1,
                text: "A ".to_string(),
            }
        );
    }

    #[test]
    fn an_escaped_key_is_never_part_of_a_macro_key() {
        let mut e = macro_engine(Method::Viqr, &[("ab", "X")]);
        // `a\b` is the word `ab` in VIQR, but the escaped `b` is a literal, so
        // the key is not `ab` as typed and no macro applies.
        assert_eq!(type_keys(&mut e, "a\\b"), "ab");
        assert_eq!(e.key(' '), Action::PassThrough);
    }

    #[test]
    fn a_disabled_engine_expands_nothing() {
        let mut e = Engine::new(Options {
            enabled: false,
            ..Options::default()
        });
        e.set_macros(crate::Macros::new(vec![("vn".to_string(), "x".to_string())]).expect("ok"));
        assert_eq!(e.key('v'), Action::PassThrough);
        assert_eq!(e.key(' '), Action::PassThrough);
    }

    #[test]
    fn a_macro_text_follows_the_output_form() {
        let mut e = Engine::new(Options {
            unicode: UnicodeForm::Nfd,
            ..Options::default()
        });
        e.set_macros(
            crate::Macros::new(vec![("vn".to_string(), "Việt Nam".to_string())]).expect("ok"),
        );
        type_keys(&mut e, "vn");
        assert_eq!(
            e.key(' '),
            Action::Replace {
                before: 2,
                text: format!("{} ", crate::unicode::to_nfd("Việt Nam")),
            }
        );
    }

    #[test]
    fn a_plain_token_has_exact_typed_keys() {
        let mut e = engine(Method::Telex);
        e.key('a');
        e.key('a');
        assert_eq!(e.exact_typed_keys(), Some("aa".to_string()));
    }

    #[test]
    fn a_token_with_an_escaped_key_or_a_pending_escape_is_not_exact() {
        let mut escaped = engine(Method::Viqr);
        escaped.key('a');
        escaped.key('\\');
        escaped.key('b');
        assert_eq!(escaped.exact_typed_keys(), None);
        let mut pending = engine(Method::Viqr);
        pending.key('a');
        pending.key('\\');
        assert_eq!(pending.exact_typed_keys(), None);
    }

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
    fn viqr_backspace_clears_a_pending_escape_without_eating_a_key() {
        let mut e = engine(Method::Viqr);
        assert_eq!(type_keys(&mut e, "d"), "d");
        let _ = e.key('\\');
        // Backspace drops the buffered escape; the `d` stays.
        assert_eq!(
            e.backspace(),
            Action::Replace {
                before: 0,
                text: String::new()
            }
        );
        assert_eq!(e.raw_keys(), "d");
        assert_eq!(e.text(), "d");
        assert!(e.is_composing());
        // A second backspace now removes the `d`.
        assert_eq!(e.backspace().is_pass_through(), false);
        assert_eq!(e.text(), "");
        assert!(!e.is_composing());
    }

    #[test]
    fn viqr_escape_restores_a_pending_escape() {
        let mut e = engine(Method::Viqr);
        let _ = e.key('\\');
        assert_eq!(
            e.escape(),
            Action::Replace {
                before: 0,
                text: "\\".to_string()
            }
        );
        assert!(!e.is_composing());
        assert_eq!(e.text(), "");
    }

    #[test]
    fn disabled_backspace_passes_through_and_closes() {
        let mut e = engine(Method::Telex);
        e.key('v');
        e.set_enabled(false);
        assert_eq!(e.backspace(), Action::PassThrough);
        assert!(!e.is_composing());
        assert_eq!(e.text(), "");
    }

    #[test]
    fn disabled_escape_passes_through_and_closes() {
        let mut e = engine(Method::Telex);
        e.key('v');
        e.set_enabled(false);
        assert_eq!(e.escape(), Action::PassThrough);
        assert!(!e.is_composing());
        assert_eq!(e.text(), "");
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
        assert_eq!(type_keys(&mut e, "bS"), "bS");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Ban"), "Ban");
    }

    #[test]
    fn every_letter_keeps_the_case_it_was_typed_in() {
        // The case belongs to the letter: a modifier never changes it and a
        // capital letter is never silently lowered.
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "tOans"), "tOán");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Toans"), "Toán");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "TOANS"), "TOÁN");
    }

    #[test]
    fn capitals_are_preserved() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Vieejt"), "Việt");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "VIEEJT"), "VIỆT");
    }

    #[test]
    fn the_stroke_follows_the_case_of_the_key_that_created_it() {
        // `d` `D` and `D` `d` both produce `Đ`.
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "dD"), "Đ");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "Dd"), "Đ");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "dd"), "đ");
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
    fn the_unicode_form_can_be_changed_mid_word() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "vieejt"), "việt");
        // The form changes the number of characters, so the whole tail of the
        // word is replaced.
        assert_eq!(
            e.set_unicode_form(UnicodeForm::Nfd),
            Action::Replace {
                before: 2,
                text: "e\u{0323}\u{0302}t".to_string(),
            }
        );
        assert_eq!(e.text(), "vie\u{0323}\u{0302}t");
    }

    #[test]
    fn repeating_a_modifier_cancels_it_and_emits_the_key() {
        // The specification pins these three cases (07 §7.2): a repeated
        // tone key, a repeated shape key and a repeated stroke key.
        for (keys, expected) in [("ass", "as"), ("aww", "aw"), ("ddd", "dd")] {
            let mut e = engine(Method::Telex);
            assert_eq!(type_keys(&mut e, keys), expected, "the keys {keys:?}");
        }
    }

    #[test]
    fn a_replacement_never_splits_a_letter() {
        let mut e = Engine::new(Options {
            method: Method::Telex,
            unicode: UnicodeForm::Nfd,
            ..Options::default()
        });
        assert_eq!(
            e.key('v'),
            Action::Replace {
                before: 0,
                text: "v".to_string()
            }
        );
        assert_eq!(
            e.key('i'),
            Action::Replace {
                before: 0,
                text: "i".to_string()
            }
        );
        assert_eq!(
            e.key('e'),
            Action::Replace {
                before: 0,
                text: "e".to_string()
            }
        );
        // The tone adds a mark to the letter, so the whole letter is
        // replaced: the caret never comes to rest between the base and the
        // mark.
        assert_eq!(
            e.key('e'),
            Action::Replace {
                before: 1,
                text: "e\u{0302}".to_string()
            }
        );
    }

    #[test]
    fn the_engine_can_write_nfd_from_the_start() {
        let mut e = Engine::new(Options {
            method: Method::Telex,
            unicode: UnicodeForm::Nfd,
            ..Options::default()
        });
        assert_eq!(type_keys(&mut e, "vieejt"), "vie\u{0323}\u{0302}t");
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
    fn deterministic_across_runs() {
        let mut first = engine(Method::Telex);
        let mut second = engine(Method::Telex);
        let text = type_keys(&mut first, "nghieengs");
        assert_eq!(text, type_keys(&mut second, "nghieengs"));
    }

    #[test]
    fn repeating_a_modifier_emits_the_key_literally() {
        // `docs/planning/07-spec-engine.md` §7.2: the second key cancels the
        // modifier *and* is typed literally.
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "ass"), "as");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "aww"), "aw");
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "ddd"), "dd");
    }

    #[test]
    fn a_token_is_bounded_by_the_limit() {
        let mut e = Engine::new(Options {
            max_token_chars: 4,
            ..Options::default()
        });
        // `bceh` has no modifier keys, so the letters stay literal. Four keys
        // fit in the token; the fifth commits it and starts a new one.
        assert_eq!(type_keys(&mut e, "bceh"), "bceh");
        assert_eq!(e.text(), "bceh");
        assert_eq!(type_keys(&mut e, "i"), "i");
        assert_eq!(e.text(), "i");
    }

    #[test]
    fn changing_the_method_commits_the_pending_word() {
        let mut e = engine(Method::Telex);
        assert_eq!(type_keys(&mut e, "vieejt"), "việt");
        e.set_options(Options {
            method: Method::Vni,
            ..Options::default()
        });
        assert!(!e.is_composing());
        assert_eq!(e.text(), "");
    }

    /// Deterministic xorshift generator, so a failure is reproducible.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn pick(&mut self, alphabet: &[char]) -> char {
            let index = (self.next() % alphabet.len() as u64) as usize;
            alphabet.get(index).copied().unwrap_or('a')
        }
    }

    const KEYS: &[char] = &[
        'a', 'b', 'c', 'd', 'e', 'g', 'h', 'i', 'k', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u',
        'v', 'x', 'y', 'w', 'z', 'f', 'j', '1', '2', '5', '7', '9', '^', '\'', '`', '[', ']', '\\',
    ];

    #[test]
    fn the_incremental_state_always_equals_a_full_replay() {
        // The engine keeps the composed word in memory and updates it key by
        // key. The history stays the source of truth, so recomputing the word
        // from it must give exactly the same result — after every key, for
        // every method.
        let mut rng = Rng(0x5EED_1234_ABCD_00A1);
        for method in [
            Method::Telex,
            Method::SimpleTelex,
            Method::Vni,
            Method::Viqr,
        ] {
            for _case in 0..200 {
                let len = 1 + (rng.next() % 24) as usize;
                let keys: String = (0..len).map(|_| rng.pick(KEYS)).collect();
                let mut e = engine(method);
                for ch in keys.chars() {
                    e.key(ch);
                    let incremental = e.word.render(e.options.tone_style);
                    e.rebuild();
                    assert_eq!(
                        e.word.render(e.options.tone_style),
                        incremental,
                        "replay differs for {keys:?} ({method:?})"
                    );
                }
            }
        }
    }

    #[test]
    fn backspace_restores_the_same_word_as_a_replay() {
        let mut rng = Rng(0x0BAD_F00D_1234_5678);
        for method in [Method::Telex, Method::Vni, Method::Viqr] {
            for _case in 0..200 {
                let len = 1 + (rng.next() % 16) as usize;
                let keys: String = (0..len).map(|_| rng.pick(KEYS)).collect();
                let mut e = engine(method);
                for ch in keys.chars() {
                    e.key(ch);
                }
                e.backspace();
                let after_backspace = e.word.render(e.options.tone_style);
                e.rebuild();
                assert_eq!(
                    e.word.render(e.options.tone_style),
                    after_backspace,
                    "backspace differs from the replay for {keys:?} ({method:?})"
                );
            }
        }
    }

    #[test]
    fn an_unchanged_option_set_keeps_an_open_viqr_escape() {
        let mut e = engine(Method::Viqr);
        // One word buffer across the whole sequence, as `type_keys` keeps one
        // for a single call. The rule update sits between the escape and the
        // quote: it must not end the escape, so the quote is a literal.
        let mut buffer = String::new();
        let mut feed = |e: &mut Engine, ch: char| {
            if let Action::Replace { before, text } = e.key(ch) {
                let keep = buffer.chars().count().saturating_sub(before);
                buffer = buffer.chars().take(keep).collect();
                buffer.push_str(&text);
            }
        };
        feed(&mut e, 'a');
        feed(&mut e, '\\');
        let same = e.options();
        e.set_options(same);
        feed(&mut e, '\'');
        assert_eq!(buffer, "a'");
    }

    #[test]
    fn an_escaped_literal_is_bounded_by_the_token_limit() {
        let mut e = Engine::new(Options {
            method: Method::Viqr,
            max_token_chars: 2,
            ..Options::default()
        });
        // A full token is closed before the escaped letter, as before any key.
        assert_eq!(type_keys(&mut e, "bc\\a"), "bca");
        assert_eq!(e.text(), "a");
        // Repeated escape pairs never hold more keys than the limit.
        type_keys(&mut e, "\\a\\a\\a\\a");
        assert!(e.raw_keys().chars().count() <= 2, "{}", e.raw_keys());
    }

    #[test]
    fn a_full_token_is_closed_and_the_next_key_is_appended() {
        let mut e = Engine::new(Options {
            method: Method::Telex,
            max_token_chars: 2,
            ..Options::default()
        });
        e.key('b');
        e.key('c');
        // The token is closed before the key, so the host appends the new
        // token's text: `before` counts nothing of the closed token.
        match e.key('d') {
            Action::Replace { before, text } => {
                assert_eq!(before, 0);
                assert_eq!(text, "d");
            }
            _ => panic!("the key must replace nothing and append its token"),
        }
    }
}
