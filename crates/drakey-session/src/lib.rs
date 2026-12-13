//! Adapter-facing orchestration: one session per focused field.
//!
//! The engine ([`drakey_core`]) turns keys into edits. The session adds the
//! three things an adapter knows and the engine must not:
//!
//! * **capabilities** — what the host application can do: delete text before
//!   the caret, show a preedit, report the text around the caret,
//! * **secure fields** — a password box gets no composition at all,
//! * **the safety check** — before the session deletes text, the text around
//!   the caret must still end with what the engine inserted. If it does not,
//!   the host changed the text under us: the token is abandoned and the key
//!   is passed through. This single rule is what prevents the "the IME
//!   deleted my paragraph" class of bugs
//!   ([07 §11](../docs/planning/07-spec-engine.md)).
//!
//! The session has no I/O and no global state: one instance per focused
//! field, owned by the adapter's UI thread.

use std::fmt;

use drakey_core::{Action, Engine, Options, ToneStyle};

/// What the host application can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// The host can delete text before the caret.
    ///
    /// Without it the session cannot edit inline and must compose in a
    /// preedit window.
    pub delete_before: bool,
    /// The host can show a preedit (underlined) string.
    ///
    /// Without it the session cannot compose at all when the policy asks for
    /// a preedit.
    pub preedit: bool,
    /// The host can report the text around the caret.
    ///
    /// With it the session can check that the text it is about to replace is
    /// still the text it wrote.
    pub surrounding_text: bool,
}

impl Default for Capabilities {
    fn default() -> Self {
        Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: false,
        }
    }
}

/// When the session may edit the text inline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InlineEdit {
    /// Always edit inline; if the host cannot, the session does not compose.
    Always,
    /// Edit inline when the host allows it and the application is not on the
    /// preedit list.
    #[default]
    Auto,
    /// Never edit inline: always compose in a preedit window.
    Never,
}

/// What the session asks the host to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Replace `before` characters before the caret with `text`.
    Replace {
        /// How many characters to delete before the caret.
        before: usize,
        /// The text to insert.
        text: String,
    },
    /// Show `text` as the preedit string; it is not in the document yet.
    Preedit {
        /// The text to show.
        text: String,
    },
    /// Put the preedit string into the document.
    CommitPreedit {
        /// The text to commit.
        text: String,
    },
}

/// Why the session did what it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// Everything is fine.
    #[default]
    Ok,
    /// The field is secure: nothing is composed.
    Secure,
    /// The host changed the text around the caret; the token was abandoned.
    SurroundingMismatch,
    /// The host cannot do what the policy asks for.
    Unsupported,
}

/// The result of a key or an event.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// The key was consumed; the host must not pass it on.
    pub consumed: bool,
    /// What the host must do, in order.
    pub effects: Vec<Effect>,
    /// Why the session did what it did.
    pub status: Status,
}

impl Outcome {
    /// An outcome that does nothing.
    fn idle(status: Status) -> Self {
        Outcome {
            consumed: false,
            effects: Vec::new(),
            status,
        }
    }
}

/// An event that is not a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// A field got the focus.
    FocusIn {
        /// The application that has the focus, if the host knows it.
        app: Option<String>,
    },
    /// The field lost the focus.
    FocusOut,
    /// The host reset the field.
    Reset,
    /// The field became secure (a password box) or stopped being one.
    SecureInput(bool),
    /// The host reported the text around the caret.
    SurroundingText(Option<String>),
    /// The application changed the text around the caret.
    AppTextChanged,
}

/// How the session composes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Edit the document in place.
    Inline,
    /// Compose in a preedit window and commit at the end.
    Preedit,
    /// The host cannot do what the policy asks for: do not compose.
    Refuse,
}

/// The applications that must not be edited inline.
///
/// The list is data ([07 §11](../docs/planning/07-spec-engine.md)), never a
/// name hard-coded in the session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppPolicy {
    entries: Vec<AppEntry>,
}

/// One application on the preedit list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    /// The application name; it is matched case-insensitively.
    pub name: String,
    /// Why the application needs a preedit, if the file says so.
    pub reason: Option<String>,
}

/// A problem in an application policy file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError {
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PolicyError {}

impl AppPolicy {
    /// Read a policy from the TOML file format.
    ///
    /// ```toml
    /// schema = 1
    ///
    /// [[app]]
    /// name = "Some Editor"
    /// reason = "rewrites the text after a commit"
    /// ```
    pub fn parse(text: &str) -> Result<AppPolicy, PolicyError> {
        let document = drakey_methods::toml::parse(text).map_err(|error| PolicyError {
            message: format!("invalid TOML: {error}"),
        })?;
        if let Some(schema) = document.get("schema") {
            let schema = schema.as_integer().ok_or_else(|| PolicyError {
                message: "'schema' must be an integer".to_string(),
            })?;
            if schema != 1 {
                return Err(PolicyError {
                    message: format!(
                        "unsupported schema version {schema}; this loader reads version 1"
                    ),
                });
            }
        }
        let mut entries: Vec<AppEntry> = Vec::new();
        if let Some(value) = document.get("app") {
            let items = value.as_array().ok_or_else(|| PolicyError {
                message: "'app' must be an array of tables".to_string(),
            })?;
            for item in items {
                let table = item.as_table().ok_or_else(|| PolicyError {
                    message: "every entry of 'app' must be a table".to_string(),
                })?;
                for key in table.keys() {
                    if key != "name" && key != "reason" {
                        return Err(PolicyError {
                            message: format!("unknown field {key:?} in an 'app' entry"),
                        });
                    }
                }
                let name = table
                    .get("name")
                    .and_then(drakey_methods::toml::Value::as_str)
                    .ok_or_else(|| PolicyError {
                        message: "every entry of 'app' needs a 'name'".to_string(),
                    })?;
                if name.trim().is_empty() {
                    return Err(PolicyError {
                        message: "the name of an 'app' entry must not be empty".to_string(),
                    });
                }
                let reason = table
                    .get("reason")
                    .and_then(drakey_methods::toml::Value::as_str)
                    .map(str::to_string);
                entries.push(AppEntry {
                    name: name.trim().to_string(),
                    reason,
                });
            }
        }
        Ok(AppPolicy { entries })
    }

    /// The entries of the policy.
    #[must_use]
    pub fn entries(&self) -> &[AppEntry] {
        &self.entries
    }

    /// True when the application must compose in a preedit window.
    #[must_use]
    pub fn requires_preedit(&self, app: &str) -> bool {
        let wanted = app.trim().to_lowercase();
        self.entries
            .iter()
            .any(|entry| entry.name.to_lowercase() == wanted)
    }
}

/// The composition state of one focused field.
#[derive(Debug, Clone)]
pub struct Session {
    engine: Engine,
    capabilities: Capabilities,
    inline_edit: InlineEdit,
    policy: AppPolicy,
    secure: bool,
    app: Option<String>,
    /// The text around the caret, when the host reports it.
    surrounding: Option<String>,
}

/// A read-only view of the session, for diagnostics and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionState {
    /// The raw keys of the open token.
    pub raw_keys: String,
    /// The text the engine would show.
    pub text: String,
    /// Whether the session composes in a preedit window.
    pub preedit: bool,
    /// Whether the field is secure.
    pub secure: bool,
    /// The application that has the focus.
    pub app: Option<String>,
}

impl Session {
    /// Create a session with the given engine options.
    #[must_use]
    pub fn new(options: Options) -> Self {
        Session {
            engine: Engine::new(options),
            capabilities: Capabilities::default(),
            inline_edit: InlineEdit::default(),
            policy: AppPolicy::default(),
            secure: false,
            app: None,
            surrounding: None,
        }
    }

    /// Tell the session what the host can do.
    pub fn set_capabilities(&mut self, capabilities: Capabilities) {
        self.capabilities = capabilities;
    }

    /// Set the inline-edit policy.
    pub fn set_inline_edit(&mut self, inline_edit: InlineEdit) {
        self.inline_edit = inline_edit;
    }

    /// Set the application policy (the preedit list).
    pub fn set_app_policy(&mut self, policy: AppPolicy) {
        self.policy = policy;
    }

    /// Change the tone-placement style of the open word.
    pub fn set_tone_style(&mut self, style: ToneStyle) -> Outcome {
        let action = self.engine.set_tone_style(style);
        match action {
            Action::PassThrough => Outcome::idle(Status::Ok),
            Action::Replace { before, text } => {
                if self.is_preedit() {
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Preedit { text }],
                        status: Status::Ok,
                    }
                } else {
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Replace { before, text }],
                        status: Status::Ok,
                    }
                }
            }
        }
    }

    /// True when the session composes in a preedit window.
    #[must_use]
    pub fn is_preedit(&self) -> bool {
        self.mode() == Mode::Preedit
    }

    /// The current mode.
    ///
    /// The policy asks for a mode, the host decides whether it can be
    /// honoured: a preedit that the host cannot show means the session does
    /// not compose at all.
    fn mode(&self) -> Mode {
        let app_forces_preedit = match &self.app {
            Some(app) => self.policy.requires_preedit(app),
            None => false,
        };
        let wanted = match self.inline_edit {
            InlineEdit::Never => Mode::Preedit,
            InlineEdit::Always => {
                if self.capabilities.delete_before {
                    Mode::Inline
                } else {
                    Mode::Refuse
                }
            }
            InlineEdit::Auto => {
                if !self.capabilities.delete_before || app_forces_preedit {
                    Mode::Preedit
                } else {
                    Mode::Inline
                }
            }
        };
        match wanted {
            Mode::Preedit if !self.capabilities.preedit => Mode::Refuse,
            other => other,
        }
    }

    /// Offer a key to the session.
    pub fn key(&mut self, ch: char) -> Outcome {
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        match self.mode() {
            Mode::Refuse => Outcome::idle(Status::Unsupported),
            Mode::Preedit => self.key_preedit(ch),
            Mode::Inline => self.key_inline(ch),
        }
    }

    /// Delete one typed key.
    pub fn backspace(&mut self) -> Outcome {
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        match self.mode() {
            Mode::Refuse => Outcome::idle(Status::Unsupported),
            Mode::Preedit => {
                let action = self.engine.backspace();
                self.preedit_outcome(action)
            }
            Mode::Inline => {
                let previous = self.engine.text();
                let action = self.engine.backspace();
                match action {
                    Action::PassThrough => Outcome::idle(Status::Ok),
                    Action::Replace { before, text } => {
                        if before > 0 && !self.surrounding_ends_with(&previous) {
                            return self.abandon();
                        }
                        Outcome {
                            consumed: true,
                            effects: vec![Effect::Replace { before, text }],
                            status: Status::Ok,
                        }
                    }
                }
            }
        }
    }

    /// Abandon the composition and restore the literal keys.
    pub fn escape(&mut self) -> Outcome {
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        let action = self.engine.escape();
        match action {
            Action::PassThrough => Outcome::idle(Status::Ok),
            Action::Replace { before, text } => {
                if self.is_preedit() {
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Preedit { text }],
                        status: Status::Ok,
                    }
                } else {
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Replace { before, text }],
                        status: Status::Ok,
                    }
                }
            }
        }
    }

    /// Handle an event that is not a key.
    pub fn event(&mut self, event: SessionEvent) -> Outcome {
        match event {
            SessionEvent::FocusIn { app } => {
                self.app = app;
                self.engine.reset();
                self.surrounding = None;
                Outcome::idle(Status::Ok)
            }
            SessionEvent::FocusOut => {
                let effects = self.commit();
                self.reset();
                Outcome {
                    consumed: false,
                    effects,
                    status: Status::Ok,
                }
            }
            SessionEvent::Reset => {
                self.reset();
                Outcome::idle(Status::Ok)
            }
            SessionEvent::SecureInput(secure) => {
                self.secure = secure;
                self.engine.reset();
                self.surrounding = None;
                Outcome::idle(Status::Ok)
            }
            SessionEvent::SurroundingText(text) => {
                self.surrounding = text;
                Outcome::idle(Status::Ok)
            }
            SessionEvent::AppTextChanged => {
                // The application rewrote the text: the open token is not ours
                // any more, so it is dropped rather than applied to the wrong
                // place.
                self.engine.reset();
                self.surrounding = None;
                Outcome::idle(Status::Ok)
            }
        }
    }

    /// Forget the open token.
    pub fn reset(&mut self) {
        self.engine.reset();
        self.surrounding = None;
    }

    /// A read-only view of the session.
    #[must_use]
    pub fn snapshot(&self) -> SessionState {
        SessionState {
            raw_keys: self.engine.raw_keys(),
            text: self.engine.text(),
            preedit: self.is_preedit(),
            secure: self.secure,
            app: self.app.clone(),
        }
    }

    /// The engine of the session, for adapters that need the raw view.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Compose inline: the document holds the text.
    fn key_inline(&mut self, ch: char) -> Outcome {
        let previous = self.engine.text();
        let action = self.engine.key(ch);
        match action {
            Action::PassThrough => {
                // The token ended; its text is already in the document.
                self.surrounding = None;
                Outcome::idle(Status::Ok)
            }
            Action::Replace { before, text } => {
                if before > 0 && !self.surrounding_ends_with(&previous) {
                    return self.abandon();
                }
                Outcome {
                    consumed: true,
                    effects: vec![Effect::Replace { before, text }],
                    status: Status::Ok,
                }
            }
        }
    }

    /// Compose in a preedit window: the document is untouched until the end.
    fn key_preedit(&mut self, ch: char) -> Outcome {
        // The engine closes the token when a key ends it, so the composed text
        // is read before the key is offered.
        let composed = self.engine.text();
        let action = self.engine.key(ch);
        match action {
            Action::PassThrough => {
                // The token ended: commit it and let the key through.
                let effects = self.commit_preedit(composed);
                Outcome {
                    consumed: false,
                    effects,
                    status: Status::Ok,
                }
            }
            Action::Replace { .. } => Outcome {
                consumed: true,
                effects: vec![Effect::Preedit {
                    text: self.engine.text(),
                }],
                status: Status::Ok,
            },
        }
    }

    /// The outcome of an engine action in preedit mode.
    fn preedit_outcome(&self, action: Action) -> Outcome {
        match action {
            Action::PassThrough => Outcome::idle(Status::Ok),
            Action::Replace { .. } => Outcome {
                consumed: true,
                effects: vec![Effect::Preedit {
                    text: self.engine.text(),
                }],
                status: Status::Ok,
            },
        }
    }

    /// Drop the token because the host changed the text around the caret.
    fn abandon(&mut self) -> Outcome {
        self.engine.reset();
        self.surrounding = None;
        Outcome::idle(Status::SurroundingMismatch)
    }

    /// True when the text around the caret still ends with what the engine
    /// wrote.
    ///
    /// When the host does not report the surrounding text, nothing is checked:
    /// the session trusts the host.
    fn surrounding_ends_with(&self, previous: &str) -> bool {
        match &self.surrounding {
            None => true,
            Some(text) => text.ends_with(previous),
        }
    }

    /// Commit whatever the session owes the document.
    fn commit(&mut self) -> Vec<Effect> {
        if self.is_preedit() {
            let text = self.engine.text();
            self.commit_preedit(text)
        } else {
            self.engine.reset();
            Vec::new()
        }
    }

    /// Put the preedit string into the document.
    fn commit_preedit(&mut self, text: String) -> Vec<Effect> {
        self.engine.reset();
        if text.is_empty() {
            Vec::new()
        } else {
            vec![Effect::CommitPreedit { text }]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AppPolicy, Capabilities, Effect, Options, Outcome, Session, SessionEvent, Status};

    fn session() -> Session {
        Session::new(Options::default())
    }

    #[test]
    fn a_key_is_consumed_and_replaces_the_text() {
        let mut session = session();
        let outcome = session.key('a');
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 0,
                text: "a".to_string()
            }]
        );
    }

    #[test]
    fn a_secure_field_composes_nothing() {
        let mut session = session();
        session.event(SessionEvent::SecureInput(true));
        let outcome = session.key('a');
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
        assert_eq!(outcome.status, Status::Secure);
    }

    #[test]
    fn a_host_that_cannot_delete_composes_in_a_preedit() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        let outcome = session.key('a');
        assert_eq!(
            outcome.effects,
            vec![Effect::Preedit {
                text: "a".to_string()
            }]
        );
        assert!(session.is_preedit());
    }

    #[test]
    fn a_host_that_cannot_do_the_policy_composes_nothing() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: false,
            surrounding_text: false,
        });
        let outcome = session.key('a');
        assert!(!outcome.consumed);
        assert_eq!(outcome.status, Status::Unsupported);
    }

    #[test]
    fn a_preedit_is_committed_when_the_token_ends() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.key('i');
        let outcome = session.key(' ');
        assert!(!outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::CommitPreedit {
                text: "vi".to_string()
            }]
        );
    }

    #[test]
    fn an_application_on_the_preedit_list_composes_in_a_preedit() {
        let mut session = session();
        session.set_app_policy(
            AppPolicy::parse("schema = 1\n\n[[app]]\nname = \"Editor\"\n").unwrap(),
        );
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        session.event(SessionEvent::FocusIn {
            app: Some("editor".to_string()),
        });
        assert!(session.is_preedit());
    }

    #[test]
    fn the_text_around_the_caret_must_still_match() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("hello".to_string())));
        session.key('a');
        // The host rewrote the text: the session must not delete anything.
        session.event(SessionEvent::SurroundingText(Some("HELLO".to_string())));
        let outcome = session.key('s');
        assert!(!outcome.consumed);
        assert_eq!(outcome.status, Status::SurroundingMismatch);
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn a_token_that_still_matches_is_replaced() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("hello".to_string())));
        session.key('a');
        session.event(SessionEvent::SurroundingText(Some("helloa".to_string())));
        let outcome = session.key('s');
        assert!(outcome.consumed);
        assert_eq!(outcome.status, Status::Ok);
    }

    #[test]
    fn the_snapshot_describes_the_open_token() {
        let mut session = session();
        session.key('v');
        session.key('i');
        let state = session.snapshot();
        assert_eq!(state.raw_keys, "vi");
        assert_eq!(state.text, "vi");
        assert!(!state.preedit);
        assert!(!state.secure);
    }

    #[test]
    fn an_outcome_without_effects_is_the_default() {
        let outcome = Outcome::default();
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
        assert_eq!(outcome.status, Status::Ok);
    }
}
