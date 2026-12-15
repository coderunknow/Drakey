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

use drakey_core::{
    to_nfc, to_nfd, Action, Engine, Macros, Method, Options, ToneStyle, UnicodeForm,
};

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

impl InlineEdit {
    /// The short name of the policy, for the CLI and the configuration file.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            InlineEdit::Always => "always",
            InlineEdit::Auto => "auto",
            InlineEdit::Never => "never",
        }
    }

    /// Parses a policy name (`always`, `auto`, `never`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "always" => Some(InlineEdit::Always),
            "auto" => Some(InlineEdit::Auto),
            "never" => Some(InlineEdit::Never),
            _ => None,
        }
    }
}

/// What the session asks the host to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Replace `before` code points before the caret with `text`.
    Replace {
        /// How many code points to delete before the caret.
        ///
        /// The count is in code points, not in grapheme clusters, because
        /// that is what the host deletes
        /// (`docs/planning/07-spec-engine.md` §10).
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

/// What the session does in one application.
///
/// A rule is data: the configuration file holds them, the session applies
/// them. The name is matched case-insensitively, like every application name
/// in Drakey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRule {
    /// The application name.
    pub name: String,
    /// False when the Vietnamese engine stays out of that application.
    pub enabled: bool,
    /// The method to use in that application, if it differs.
    pub method: Option<Method>,
    /// True when the application composes in a preedit window.
    pub preedit: bool,
    /// Why the rule exists, if the file says so.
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
    /// Read a policy as the tools do.
    ///
    /// A file of a newer schema version is read as an empty policy, with a
    /// warning: the defaults, as ADR-0012 says for the configuration. Everything
    /// else is read exactly as [`AppPolicy::parse`] reads it.
    pub fn load(text: &str) -> Result<(AppPolicy, Vec<String>), PolicyError> {
        // The schema is read first: a newer file is read as the defaults even
        // when the rest of it uses keys that this version does not read.
        let newer = drakey_methods::toml::parse(text)
            .ok()
            .and_then(|document| document.get("schema").and_then(|value| value.as_integer()))
            .filter(|schema| *schema > 1);
        if let Some(schema) = newer {
            let warning = format!("schema version {schema} is newer than 1; the defaults are used");
            return Ok((AppPolicy::default(), vec![warning]));
        }
        Ok((AppPolicy::parse(text)?, Vec::new()))
    }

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
                let reason = match table.get("reason") {
                    Some(value) => Some(
                        value
                            .as_str()
                            .ok_or_else(|| PolicyError {
                                message: "'reason' of an 'app' entry must be a string".to_string(),
                            })?
                            .to_string(),
                    ),
                    None => None,
                };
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

    /// Add an application to the policy.
    ///
    /// The name is matched case-insensitively, so it is stored trimmed. An
    /// application that is already on the list is updated, not duplicated.
    pub fn add_app(&mut self, name: &str, reason: Option<&str>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let reason = reason.map(str::to_string);
        for entry in &mut self.entries {
            if entry.name.to_lowercase() == name.to_lowercase() {
                entry.reason = reason;
                return;
            }
        }
        self.entries.push(AppEntry {
            name: name.to_string(),
            reason,
        });
    }

    /// Removes an application from the list. Returns false when it was not
    /// there.
    pub fn remove_app(&mut self, name: &str) -> bool {
        let wanted = name.trim().to_lowercase();
        let before = self.entries.len();
        self.entries
            .retain(|entry| entry.name.to_lowercase() != wanted);
        self.entries.len() != before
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
    /// The per-application rules, applied when the focus changes.
    rules: Vec<AppRule>,
    /// The policy entries that a rule added, so clearing the rules removes
    /// only those and never an entry of the user's own policy.
    rule_apps: Vec<String>,
    /// The method the session was created with; a rule may override it.
    base_method: Method,
    /// Whether the session was created enabled. A focus change without a rule
    /// restores this value, so a session created disabled stays disabled.
    base_enabled: bool,
    /// The session's model of the text at the caret, in the host's own code
    /// points.
    ///
    /// The value comes from the host's report and is then updated with every
    /// edit the session asks for, so the safety check compares the host's
    /// text with the text the session believes it wrote. It is kept raw,
    /// because a deletion counts the host's code points, which differ from
    /// the engine's when the host decomposes text. `None` means the text is
    /// not known: the session then trusts the host.
    surrounding: Option<String>,
    /// The word the session ended last, while the host can still undo it.
    last_word: Option<LastWord>,
}

/// A word the session ended in the document, with the keys that typed it.
///
/// Only the last word is kept, and it is dropped by the next key or event:
/// restoring a word is possible only right after it was ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LastWord {
    /// The text the document must end with: the word and its break key.
    written: String,
    /// The keys as typed, with the break key.
    typed: String,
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
            rules: Vec::new(),
            rule_apps: Vec::new(),
            base_method: options.method,
            base_enabled: options.enabled,
            surrounding: None,
            last_word: None,
        }
    }

    /// Tell the session what the host can do.
    ///
    /// Changing the capabilities can change the mode (inline needs
    /// `delete_before`, preedit needs `preedit`). When the mode changes while a
    /// word is open, the word is dropped: the inline text is already in the
    /// document, and committing it again from a preedit window would write it
    /// twice. The returned effects are the host's: the composed text of an open
    /// preedit is committed here.
    pub fn set_capabilities(&mut self, capabilities: Capabilities) -> Vec<Effect> {
        let before = self.mode();
        self.capabilities = capabilities;
        self.drop_token_if_the_mode_changed(before)
    }

    /// Set the inline-edit policy.
    ///
    /// See [`Session::set_capabilities`] for what happens to an open word and
    /// for the returned effects.
    pub fn set_inline_edit(&mut self, inline_edit: InlineEdit) -> Vec<Effect> {
        let before = self.mode();
        self.inline_edit = inline_edit;
        self.drop_token_if_the_mode_changed(before)
    }

    /// Set the application policy (the preedit list).
    ///
    /// See [`Session::set_capabilities`] for what happens to an open word and
    /// for the returned effects.
    pub fn set_app_policy(&mut self, policy: AppPolicy) -> Vec<Effect> {
        let before = self.mode();
        self.policy = policy;
        // The entries the rules added were in the replaced policy. The rules
        // add them again, so an entry of the new policy with the same name is
        // never removed by a later rule change, and a rule that asks for a
        // preedit keeps it.
        self.rule_apps.clear();
        self.apply_rules(before)
    }

    /// Sets the per-application rules.
    ///
    /// The rule of the application in focus is applied at once, and again
    /// whenever the focus changes:
    ///
    /// * a rule that is not enabled switches the Vietnamese engine off in
    ///   that application: the keys are passed through;
    /// * a rule with a method changes the method of the engine;
    /// * a rule that asks for a preedit window puts the application on the
    ///   preedit list, so the session composes in a preedit window.
    ///
    /// The open word is dropped when the mode changes, exactly as when the
    /// capabilities or the policy change.
    pub fn set_app_rules(&mut self, rules: Vec<AppRule>) -> Vec<Effect> {
        let before = self.mode();
        self.rules = rules;
        self.apply_rules(before)
    }

    /// Adds one rule to the list and applies it.
    ///
    /// A rule for an application that is already on the list replaces the
    /// old one, so the list never holds two rules for the same application.
    pub fn add_app_rule(&mut self, rule: AppRule) -> Vec<Effect> {
        let before = self.mode();
        let name = rule.name.trim().to_string();
        self.rules
            .retain(|old| !old.name.trim().eq_ignore_ascii_case(&name));
        self.rules.push(rule);
        self.apply_rules(before)
    }

    /// Removes every rule and applies the base settings again.
    ///
    /// The policy entries that the rules added are removed too; an entry of
    /// the user's own policy stays.
    pub fn clear_app_rules(&mut self) -> Vec<Effect> {
        let before = self.mode();
        self.rules.clear();
        self.apply_rules(before)
    }

    /// The rules of the session.
    #[must_use]
    pub fn app_rules(&self) -> &[AppRule] {
        &self.rules
    }

    /// Applies the rule of the application in focus.
    ///
    /// `before` is the mode the session had before the caller changed the
    /// policy or the rules, so the caller passes it in. The open preedit is
    /// committed before the method changes: the engine closes the word on a
    /// method change, and the window would otherwise keep text that is no
    /// longer composed.
    fn apply_rules(&mut self, before: Mode) -> Vec<Effect> {
        self.last_word = None;
        let was = self.engine.options();
        let mut options = self.engine.options();
        options.method = self.base_method;
        options.enabled = self.base_enabled;
        let mut preedit: Option<(String, Option<String>)> = None;
        if let Some(app) = &self.app {
            let wanted = app.trim();
            let rule = self
                .rules
                .iter()
                .find(|rule| rule.name.trim().eq_ignore_ascii_case(wanted));
            if let Some(rule) = rule {
                options.enabled = rule.enabled;
                if let Some(method) = rule.method {
                    options.method = method;
                }
                if rule.preedit {
                    preedit = Some((rule.name.clone(), rule.reason.clone()));
                }
            }
        }
        // The engine closes the open word when the method changes, and a
        // disabled engine passes keys through. Either way the composed text of
        // a preedit the host shows is committed first. A rule that changes
        // neither keeps the window open; a mode change is handled below.
        let mut effects = Vec::new();
        let enabled_changed = options.enabled != was.enabled;
        if before == Mode::Preedit && (options.method != was.method || enabled_changed) {
            let text = self.engine.text();
            effects = self.commit_preedit(text);
        }
        self.engine.set_options(options);
        if enabled_changed {
            // A disabled engine must not keep the open word: Backspace would
            // otherwise still edit a token that the application no longer sees
            // as composed.
            self.engine.reset();
        }
        // The entries that earlier rules added go first, so an application
        // whose rule no longer asks for a preedit leaves the list.
        for name in std::mem::take(&mut self.rule_apps) {
            self.policy.remove_app(&name);
        }
        if let Some((name, reason)) = preedit {
            // An entry of the user's own policy is not the rule's to remove.
            if !self.policy.requires_preedit(&name) {
                self.policy.add_app(&name, reason.as_deref());
                self.rule_apps.push(name);
            }
        }
        effects.extend(self.drop_token_if_the_mode_changed(before));
        effects
    }

    /// Drops the open word when the composition mode changed under it.
    ///
    /// A preedit the host shows is not in the document, so it is committed
    /// when the mode leaves preedit; the commit is returned as an effect.
    fn drop_token_if_the_mode_changed(&mut self, before: Mode) -> Vec<Effect> {
        self.last_word = None;
        if before == self.mode() {
            return Vec::new();
        }
        if before == Mode::Preedit {
            let text = self.engine.text();
            self.commit_preedit(text)
        } else {
            self.engine.reset();
            self.surrounding = None;
            Vec::new()
        }
    }

    /// Change the tone-placement style of the open word.
    ///
    /// The redraw replaces the open word, so it is guarded like any other
    /// deletion: if the host rewrote the text around the caret, the token is
    /// dropped instead of redrawing text that is not ours.
    pub fn set_tone_style(&mut self, style: ToneStyle) -> Outcome {
        let previous = self.engine.text();
        let action = self.engine.set_tone_style(style);
        self.redraw(action, &previous)
    }

    /// Use these text expansions: the open word is not changed by it.
    pub fn set_macros(&mut self, macros: Macros) {
        self.engine.set_macros(macros);
    }

    /// Change the Unicode form of the composed text.
    ///
    /// The redraw replaces the open word, because the number of characters
    /// changes with the form, so it is guarded like any other deletion.
    pub fn set_unicode_form(&mut self, form: UnicodeForm) -> Outcome {
        let previous = self.engine.text();
        let action = self.engine.set_unicode_form(form);
        self.redraw(action, &previous)
    }

    /// Turns an engine action into an outcome, guarding the deletion.
    ///
    /// `previous` is the text the engine showed before the change: the text
    /// that the action replaces.
    fn redraw(&mut self, action: Action, previous: &str) -> Outcome {
        self.last_word = None;
        match action {
            Action::PassThrough => Outcome::idle(Status::Ok),
            Action::Replace { before, text } => {
                if self.is_preedit() {
                    // The composed text is not in the document: nothing is
                    // deleted from it, so the text around the caret is not
                    // checked. The window shows the whole composed text.
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Preedit {
                            text: self.engine.text(),
                        }],
                        status: Status::Ok,
                    }
                } else {
                    // An inline edit deletes `before` characters of the
                    // document, so they must still be the ones written.
                    let before = match self.host_deletion(previous, before) {
                        Some(count) => count,
                        None => return self.abandon(),
                    };
                    self.apply_write(before, &text);
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Replace { before, text }],
                        status: Status::Ok,
                    }
                }
            }
        }
    }

    /// Undo the last word: put back the keys the user typed.
    ///
    /// `around` is the text before the caret, read by the host now. The
    /// restore runs only when that text still ends with the word and its
    /// break key, so it never deletes text that is not the session's. It
    /// is refused when the host cannot report the text, when the field is
    /// secure, or when the session does not compose inline. A word can be
    /// restored once, and only right after it was ended.
    pub fn restore_last_word(&mut self, around: Option<&str>) -> Outcome {
        let Some(last) = self.last_word.take() else {
            return Outcome::idle(Status::Ok);
        };
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        if self.mode() != Mode::Inline {
            return Outcome::idle(Status::Unsupported);
        }
        let Some(text) = around else {
            return Outcome::idle(Status::Unsupported);
        };
        // The host's text is compared in the form the engine writes; the
        // deletion counts the host's own code points.
        let form = self.engine.options().unicode;
        let written = last.written.chars().count();
        let before = match host_span(form, text, &last.written, written) {
            Some(count) => count,
            None => return Outcome::idle(Status::SurroundingMismatch),
        };
        self.surrounding = None;
        Outcome {
            consumed: true,
            effects: vec![Effect::Replace {
                before,
                text: last.typed,
            }],
            status: Status::Ok,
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
        self.last_word = None;
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        if ch == '\0' {
            // A NUL is no character of a text: it ends the open word, as a
            // separator does, and is passed on. It never reaches the engine,
            // whose text must stay representable in a C string.
            return Outcome {
                consumed: false,
                effects: self.commit(),
                status: Status::Ok,
            };
        }
        match self.mode() {
            Mode::Refuse => Outcome::idle(Status::Unsupported),
            Mode::Preedit => self.key_preedit(ch),
            Mode::Inline => self.key_inline(ch),
        }
    }

    /// Delete one typed key.
    pub fn backspace(&mut self) -> Outcome {
        self.last_word = None;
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
                        let before = match self.host_deletion(&previous, before) {
                            Some(count) => count,
                            None => return self.abandon(),
                        };
                        self.apply_write(before, &text);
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
    ///
    /// The escape deletes the rendered word, so it is guarded like any other
    /// deletion: if the host rewrote the text around the caret, the token is
    /// dropped instead of deleting text that is not ours.
    pub fn escape(&mut self) -> Outcome {
        self.last_word = None;
        if self.secure {
            return Outcome::idle(Status::Secure);
        }
        if self.is_preedit() {
            // Nothing is in the document yet: the literal keys are committed
            // from the window, which closes. The keys are read before the
            // escape clears them.
            let literal = self.engine.raw_keys();
            return match self.engine.escape() {
                Action::PassThrough => Outcome::idle(Status::Ok),
                Action::Replace { .. } => Outcome {
                    consumed: true,
                    effects: self.commit_preedit(literal),
                    status: Status::Ok,
                },
            };
        }
        let previous = self.engine.text();
        let action = self.engine.escape();
        match action {
            Action::PassThrough => Outcome::idle(Status::Ok),
            Action::Replace { before, text } => {
                let before = match self.host_deletion(&previous, before) {
                    Some(count) => count,
                    None => return self.abandon(),
                };
                self.apply_write(before, &text);
                Outcome {
                    consumed: true,
                    effects: vec![Effect::Replace { before, text }],
                    status: Status::Ok,
                }
            }
        }
    }

    /// Handle an event that is not a key.
    pub fn event(&mut self, event: SessionEvent) -> Outcome {
        self.last_word = None;
        match event {
            SessionEvent::FocusIn { app } => {
                // The focus change ends the open word first: a preedit that is
                // still composed is committed to the application it belongs to.
                let before = self.mode();
                let mut effects = Vec::new();
                if before == Mode::Preedit {
                    let text = self.engine.text();
                    effects = self.commit_preedit(text);
                }
                self.app = app;
                self.engine.reset();
                self.surrounding = None;
                effects.extend(self.apply_rules(before));
                Outcome {
                    consumed: false,
                    effects,
                    status: Status::Ok,
                }
            }
            SessionEvent::FocusOut => {
                let mut effects = self.commit();
                effects.extend(self.reset());
                Outcome {
                    consumed: false,
                    effects,
                    status: Status::Ok,
                }
            }
            SessionEvent::Reset => Outcome {
                consumed: false,
                effects: self.reset(),
                status: Status::Ok,
            },
            SessionEvent::SecureInput(secure) => {
                self.secure = secure;
                Outcome {
                    consumed: false,
                    effects: self.reset(),
                    status: Status::Ok,
                }
            }
            SessionEvent::SurroundingText(text) => {
                self.surrounding = text;
                Outcome::idle(Status::Ok)
            }
            SessionEvent::AppTextChanged => {
                // The application rewrote the text: the open token is not ours
                // any more, so it is dropped rather than applied to the wrong
                // place.
                Outcome {
                    consumed: false,
                    effects: self.reset(),
                    status: Status::Ok,
                }
            }
        }
    }

    /// Forget the open token.
    ///
    /// When a preedit window is open, the returned effect clears it: the
    /// composed text is dropped, so the host must stop showing it.
    pub fn reset(&mut self) -> Vec<Effect> {
        self.last_word = None;
        let effects = if self.is_preedit() && !self.engine.text().is_empty() {
            vec![Effect::Preedit {
                text: String::new(),
            }]
        } else {
            Vec::new()
        };
        self.engine.reset();
        self.surrounding = None;
        effects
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
        // Only a non-letter ends a word: a letter always extends the token, so
        // the keys are copied only for the keys that can be restored.
        let typed = if ch.is_ascii_alphabetic() {
            None
        } else {
            self.engine.exact_typed_keys()
        };
        let action = self.engine.key(ch);
        match action {
            Action::PassThrough => {
                // The token ended; its text is already in the document, and
                // the host inserts the break key after it.
                if let Some(keys) = typed.filter(|keys| !keys.is_empty()) {
                    self.last_word = Some(LastWord {
                        written: format!("{previous}{ch}"),
                        typed: format!("{keys}{ch}"),
                    });
                }
                self.surrounding = None;
                Outcome::idle(Status::Ok)
            }
            Action::Replace { before, text } => {
                let before = match self.host_deletion(&previous, before) {
                    Some(count) => count,
                    None => return self.abandon(),
                };
                self.apply_write(before, &text);
                // A macro closes the word in this same edit, so the document
                // ends with the expansion and its break key.
                if let Some(keys) = typed.filter(|keys| !keys.is_empty()) {
                    if self.engine.raw_keys().is_empty() {
                        self.last_word = Some(LastWord {
                            written: text.clone(),
                            typed: format!("{keys}{ch}"),
                        });
                    }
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
        // A full word is committed before the key, which then goes through
        // unchanged. Otherwise the engine would drop the word that the
        // preedit still shows.
        if self.engine.would_roll_over(ch) {
            let text = self.engine.text();
            return Outcome {
                consumed: false,
                effects: self.commit_preedit(text),
                status: Status::Ok,
            };
        }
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
            Action::Replace { text, .. } => {
                // A text expansion closes the word in this edit, and its text
                // ends with the break key: that text is what the window
                // commits. An escape character that starts a word leaves no
                // composed text, so it is not an expansion; the pending escape
                // must survive it.
                let closed_by_expansion = !composed.is_empty() && !self.engine.is_composing();
                if closed_by_expansion {
                    Outcome {
                        consumed: true,
                        effects: self.commit_preedit(text),
                        status: Status::Ok,
                    }
                } else {
                    Outcome {
                        consumed: true,
                        effects: vec![Effect::Preedit {
                            text: self.engine.text(),
                        }],
                        status: Status::Ok,
                    }
                }
            }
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

    /// Records an inline edit in the session's model of the document.
    ///
    /// The edit deletes `before` characters at the caret and inserts `text`,
    /// so the model keeps the text before them and gains the new text.
    fn apply_write(&mut self, before: usize, text: &str) {
        let Some(document) = self.surrounding.as_mut() else {
            return;
        };
        let keep = document.chars().count().saturating_sub(before);
        let mut updated: String = document.chars().take(keep).collect();
        updated.push_str(text);
        *document = updated;
    }

    /// Drop the token because the host changed the text around the caret.
    fn abandon(&mut self) -> Outcome {
        self.last_word = None;
        self.engine.reset();
        self.surrounding = None;
        Outcome::idle(Status::SurroundingMismatch)
    }

    /// The host code points to delete for an edit that replaces the last
    /// `before` characters of `previous`, or `None` when the host's text does
    /// not verify the edit.
    ///
    /// When the host does not report the surrounding text, nothing is checked:
    /// the session trusts the host and the engine only deletes what it wrote.
    fn host_deletion(&self, previous: &str, before: usize) -> Option<usize> {
        if before == 0 {
            return Some(0);
        }
        let form = self.engine.options().unicode;
        match &self.surrounding {
            None => Some(before),
            Some(host) => host_span(form, host, previous, before),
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
        // The document changed in a way the session does not track, so the
        // model of the text at the caret is dropped.
        self.surrounding = None;
        if text.is_empty() {
            Vec::new()
        } else {
            vec![Effect::CommitPreedit { text }]
        }
    }
}

/// Rewrites text into the Unicode form the engine produces.
///
/// The safety check compares the host's text with the engine's output, so
/// both must use the same form (`docs/planning/09-spec-charset.md` §2).
fn to_form(form: UnicodeForm, text: &str) -> String {
    match form {
        UnicodeForm::Nfc => to_nfc(text),
        UnicodeForm::Nfd => to_nfd(text),
    }
}

/// The host code points to delete so that the text before the caret ends with
/// `previous`, with its last `before` characters replaced.
///
/// The host's text is compared in the engine's form, but the host deletes its
/// own code points, and a decomposed host has more of them than the composed
/// text the engine wrote. The count is the smallest number of trailing code
/// points whose removal leaves text that, followed by the replaced tail, is the
/// host's text in the engine's form. `None` when the host text does not end
/// with `previous` or no count matches.
fn host_span(form: UnicodeForm, host: &str, previous: &str, before: usize) -> Option<usize> {
    // Only the end of the host's text is compared, so the cost does not grow
    // with the document. The window is far longer than any word and its marks.
    let window_len = 2 * previous.chars().count() + 32;
    let mut window: Vec<char> = host.chars().rev().take(window_len).collect();
    window.reverse();
    let text: String = window.iter().collect();
    let whole = to_form(form, &text);
    if !whole.ends_with(previous) {
        return None;
    }
    if whole == text {
        // Already in the engine's form, so its characters are the host's.
        return Some(before);
    }
    let kept = previous.chars().count().checked_sub(before)?;
    let tail: String = previous.chars().skip(kept).collect();
    (0..=window.len()).find(|&count| {
        let kept: String = window.iter().take(window.len() - count).collect();
        to_form(form, &kept) + &tail == whole
    })
}

#[cfg(test)]
mod tests {
    use super::{
        AppPolicy, AppRule, Capabilities, Effect, InlineEdit, Options, Outcome, Session,
        SessionEvent, Status,
    };
    use drakey_core::{Macros, Method, UnicodeForm};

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
    fn a_word_ended_by_a_break_is_restored_to_the_typed_keys() {
        let mut session = session();
        session.key('a');
        session.key('a');
        assert!(!session.key(' ').consumed, "the host inserts the space");
        let outcome = session.restore_last_word(Some("xin â "));
        assert!(outcome.consumed);
        assert_eq!(outcome.status, Status::Ok);
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: "â ".chars().count(),
                text: "aa ".to_string()
            }]
        );
    }

    #[test]
    fn a_restore_is_refused_without_the_text_around_the_caret() {
        let mut session = session();
        session.key('a');
        session.key('a');
        session.key(' ');
        let outcome = session.restore_last_word(None);
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
        assert_eq!(outcome.status, Status::Unsupported);
    }

    #[test]
    fn a_restore_compares_the_text_in_the_form_the_engine_writes() {
        let mut session = Session::new(Options {
            unicode: UnicodeForm::Nfd,
            ..Options::default()
        });
        session.key('a');
        session.key('a');
        session.key(' ');
        // The engine writes "a" and a combining circumflex; the host reports the
        // precomposed letter, which is one code point. The host deletes that
        // letter and the space: two code points, not the three of the word.
        let outcome = session.restore_last_word(Some("xin \u{e2} "));
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 2,
                text: "aa ".to_string()
            }]
        );
    }

    #[test]
    fn a_restore_is_refused_when_the_text_changed() {
        let mut session = session();
        session.key('a');
        session.key('a');
        session.key(' ');
        let outcome = session.restore_last_word(Some("xin chào "));
        assert!(outcome.effects.is_empty());
        assert_eq!(outcome.status, Status::SurroundingMismatch);
    }

    #[test]
    fn only_the_last_word_is_restored_and_only_once() {
        let mut session = session();
        session.key('a');
        session.key('a');
        session.key(' ');
        let first = session.restore_last_word(Some("xin â "));
        assert!(first.consumed);
        let second = session.restore_last_word(Some("xin aa "));
        assert!(!second.consumed);
        assert!(second.effects.is_empty());
    }

    #[test]
    fn a_key_after_the_break_forgets_the_word() {
        let mut session = session();
        session.key('a');
        session.key('a');
        session.key(' ');
        session.key('b');
        let outcome = session.restore_last_word(Some("xin â b"));
        assert!(outcome.effects.is_empty());
    }

    #[test]
    fn a_focus_change_forgets_the_word() {
        let mut session = session();
        session.key('a');
        session.key('a');
        session.key(' ');
        session.event(SessionEvent::FocusIn { app: None });
        let outcome = session.restore_last_word(Some("xin â "));
        assert!(outcome.effects.is_empty());
    }

    #[test]
    fn a_word_with_an_escaped_key_is_not_restored() {
        let mut session = Session::new(Options {
            method: Method::Viqr,
            ..Options::default()
        });
        session.key('a');
        session.key('\\');
        session.key('b');
        session.key(' ');
        let outcome = session.restore_last_word(Some("ab "));
        assert!(outcome.effects.is_empty(), "the escape is not recoverable");
    }

    #[test]
    fn a_macro_is_restored_to_the_keys_that_typed_it() {
        let mut session = session();
        let macros =
            Macros::new(vec![("vn".to_string(), "Việt Nam".to_string())]).expect("valid macros");
        session.set_macros(macros);
        session.key('v');
        session.key('n');
        let expansion = session.key(' ');
        assert!(expansion.consumed);
        let outcome = session.restore_last_word(Some("xin Việt Nam "));
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: "Việt Nam ".chars().count(),
                text: "vn ".to_string()
            }]
        );
    }

    #[test]
    fn a_macro_in_a_preedit_window_is_committed_as_its_text() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        let macros =
            Macros::new(vec![("vn".to_string(), "Việt Nam".to_string())]).expect("valid macros");
        session.set_macros(macros);
        session.key('v');
        session.key('n');
        let outcome = session.key(' ');
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::CommitPreedit {
                text: "Việt Nam ".to_string()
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
    fn the_session_tracks_its_own_writes() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("hello".to_string())));
        session.key('v');
        session.key('i');
        session.key('e');
        session.key('e');
        // The tone key replaces the two `e`s. The host did not report the
        // text again, but the session knows what it wrote, so the word is not
        // abandoned.
        let outcome = session.key('j');
        assert!(outcome.consumed);
        assert_eq!(outcome.status, Status::Ok);
        assert_eq!(session.snapshot().text, "việ");
    }

    #[test]
    fn the_surrounding_text_is_compared_in_the_same_unicode_form() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("x".to_string())));
        session.key('a');
        session.key('s');
        // The host reports the text decomposed.
        session.event(SessionEvent::SurroundingText(Some(
            "xa\u{0301}".to_string(),
        )));
        let outcome = session.key('f');
        assert!(outcome.consumed, "the decomposed text must be recognised");
        assert_eq!(outcome.status, Status::Ok);
    }

    #[test]
    fn a_decomposed_host_is_edited_with_its_own_code_points() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("x".to_string())));
        session.key('a');
        session.key('s');
        // The host reports the text decomposed: "a" then a combining acute.
        session.event(SessionEvent::SurroundingText(Some(
            "xa\u{0301}".to_string(),
        )));
        let outcome = session.key('f');
        assert!(outcome.consumed);
        // The host deletes code points, and the decomposed "á" is two of them.
        let effects = outcome.effects.as_slice();
        assert!(
            matches!(effects, [Effect::Replace { before: 2, .. }]),
            "{effects:?}"
        );
    }

    #[test]
    fn a_full_preedit_word_is_committed_before_the_rollover() {
        let mut session = Session::new(Options {
            max_token_chars: 2,
            ..Options::default()
        });
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.set_inline_edit(InlineEdit::Never);
        session.key('a');
        session.key('s');
        let outcome = session.key('a');
        assert!(!outcome.consumed, "the key goes through to the host");
        assert_eq!(
            outcome.effects,
            vec![Effect::CommitPreedit {
                text: "á".to_string()
            }]
        );
    }

    #[test]
    fn a_full_preedit_word_is_committed_before_an_escaped_literal() {
        let mut session = Session::new(Options {
            method: Method::Viqr,
            max_token_chars: 2,
            ..Options::default()
        });
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.set_inline_edit(InlineEdit::Never);
        session.key('b');
        session.key('c');
        session.key('\\');
        let outcome = session.key('a');
        assert!(!outcome.consumed, "the literal goes through to the host");
        assert_eq!(
            outcome.effects,
            vec![Effect::CommitPreedit {
                text: "bc".to_string()
            }]
        );
    }

    #[test]
    fn a_host_that_reports_a_shaped_base_is_recognised() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.key('u');
        session.key('w');
        session.key('s');
        assert_eq!(session.snapshot().text, "ứ");
        // The host reports the shape in its precomposed form and the tone as
        // a combining mark, which is the same text.
        session.event(SessionEvent::SurroundingText(Some("ư\u{0301}".to_string())));
        let outcome = session.key('e');
        assert!(outcome.consumed, "the text of the host must be recognised");
        assert_eq!(outcome.status, Status::Ok);
    }

    #[test]
    fn changing_the_mode_drops_the_open_word() {
        let mut session = session();
        session.key('v');
        session.key('i');
        assert_eq!(session.snapshot().raw_keys, "vi");
        // The host cannot delete any more, so the session composes in a
        // preedit window. The inline text is already in the document, so the
        // word is dropped instead of being written twice.
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        assert!(session.snapshot().raw_keys.is_empty());
        let outcome = session.key('e');
        assert_eq!(
            outcome.effects,
            vec![Effect::Preedit {
                text: "e".to_string()
            }]
        );
    }

    #[test]
    fn escape_restores_the_keys_when_the_text_still_matches() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("hello".to_string())));
        session.key('v');
        session.key('i');
        let outcome = session.escape();
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 2,
                text: "vi".to_string()
            }]
        );
    }

    #[test]
    fn escape_does_not_delete_text_the_host_rewrote() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("hello".to_string())));
        session.key('v');
        // The host rewrote the text around the caret.
        session.event(SessionEvent::SurroundingText(Some("HELLO".to_string())));
        let outcome = session.escape();
        assert!(!outcome.consumed);
        assert_eq!(outcome.status, Status::SurroundingMismatch);
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn changing_the_tone_style_is_guarded_like_a_write() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: false,
            surrounding_text: true,
        });
        session.event(SessionEvent::SurroundingText(Some("x".to_string())));
        session.key('h');
        session.key('o');
        session.key('a');
        session.key('f');
        let outcome = session.set_tone_style(drakey_core::ToneStyle::New);
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 2,
                text: "oà".to_string()
            }]
        );
    }

    #[test]
    fn the_unicode_form_can_change_mid_word() {
        let mut session = session();
        for ch in "vieej".chars() {
            session.key(ch);
        }
        let outcome = session.set_unicode_form(UnicodeForm::Nfd);
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 1,
                text: "e\u{0323}\u{0302}".to_string()
            }]
        );
    }

    #[test]
    fn a_rule_changes_the_session() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        session.set_app_rules(vec![AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: Some(Method::Vni),
            preedit: true,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("editor".to_string()),
        });
        // The application is on the preedit list now.
        assert!(session.is_preedit());
        // The method of the engine changed.
        assert_eq!(session.engine().options().method, Method::Vni);
    }

    #[test]
    fn escape_in_a_preedit_commits_the_literal_keys() {
        // The window shows the composed text; Escape must put the keys the
        // user typed into the document and close the window.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('a');
        session.key('a');
        assert_eq!(session.snapshot().text, "â");
        let outcome = session.escape();
        assert!(outcome.consumed);
        assert_eq!(
            outcome.effects,
            vec![Effect::CommitPreedit {
                text: "aa".to_string()
            }]
        );
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn the_preedit_window_shows_the_whole_word_not_the_changed_part() {
        // `vieejt` ends in `t`, which only changes the tail of the render; the
        // window must still show the whole word.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        for ch in "vieej".chars() {
            session.key(ch);
        }
        let outcome = session.key('t');
        assert_eq!(
            outcome.effects,
            vec![Effect::Preedit {
                text: "việt".to_string()
            }]
        );
    }

    #[test]
    fn a_method_change_commits_the_open_preedit() {
        // The window must not keep text that is no longer composed when the
        // method changes under it. The application must be in focus, or its
        // rule does not apply and the method does not change.
        let mut session = session();
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.key('i');
        let effects = session.set_app_rules(vec![AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: Some(Method::Vni),
            preedit: true,
            reason: None,
        }]);
        assert_eq!(
            effects,
            vec![Effect::CommitPreedit {
                text: "vi".to_string()
            }]
        );
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn clearing_the_rules_removes_only_the_entries_they_added() {
        // The host must be able to show a preedit, or the mode is `Refuse`
        // and `is_preedit` says nothing about the policy.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        let policy = AppPolicy::parse("[[app]]\nname = \"Notes\"\n").expect("policy");
        session.set_app_policy(policy);
        session.set_app_rules(vec![AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: None,
            preedit: true,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(session.is_preedit());
        session.clear_app_rules();
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(!session.is_preedit(), "the rule's preedit entry must go");
        session.event(SessionEvent::FocusIn {
            app: Some("Notes".to_string()),
        });
        assert!(session.is_preedit(), "the user's own entry must stay");
    }

    #[test]
    fn an_nfd_replacement_counts_code_points_not_letters() {
        // The host deletes code points: `việt` in NFD is six of them, so
        // replacing the tone with a new one deletes the whole cluster.
        let mut session = session();
        session.set_unicode_form(UnicodeForm::Nfd);
        session.key('v');
        session.key('i');
        session.key('e');
        session.key('e');
        session.key('j');
        session.key('t');
        session.event(SessionEvent::SurroundingText(Some(
            "vie\u{0323}\u{0302}t".to_string(),
        )));
        let outcome = session.key('s');
        assert!(outcome.consumed);
        // `vi` is shared; the letter `e` with its dot and circumflex (4 code
        // points: `e`, U+0323, U+0302, `t`) is replaced by the new letter.
        assert_eq!(
            outcome.effects,
            vec![Effect::Replace {
                before: 4,
                text: "e\u{0302}\u{0301}t".to_string()
            }]
        );
    }

    #[test]
    fn a_newer_policy_schema_is_read_as_empty_with_a_warning() {
        let (policy, warnings) =
            AppPolicy::load("schema = 2\n[[app]]\nname = \"Editor\"\n").expect("read");
        assert!(policy.entries().is_empty());
        assert_eq!(warnings.len(), 1);
        let (policy, warnings) =
            AppPolicy::load("schema = 1\n[[app]]\nname = \"Editor\"\n").expect("read");
        assert_eq!(policy.entries().len(), 1);
        assert!(warnings.is_empty());
    }

    #[test]
    fn a_rule_that_changes_nothing_the_word_depends_on_keeps_the_preedit() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.key('i');
        // A rule for another application changes neither the method nor the
        // enabled flag of the open word, so the word stays open.
        let effects = session.add_app_rule(AppRule {
            name: "Other".to_string(),
            enabled: true,
            method: None,
            preedit: false,
            reason: None,
        });
        assert!(effects.is_empty(), "{effects:?}");
        let outcome = session.key('e');
        match outcome.effects.as_slice() {
            [Effect::Preedit { text }] => assert_eq!(text, "vie"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_full_preedit_word_is_committed_before_the_next_key() {
        let mut session = Session::new(Options {
            max_token_chars: 4,
            ..Options::default()
        });
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        for ch in "bbbb".chars() {
            session.key(ch);
        }
        let outcome = session.key('b');
        // The fifth key does not fit. The four letters are committed, and the
        // key goes to the host unchanged: nothing is dropped from the window.
        assert!(!outcome.consumed);
        match outcome.effects.as_slice() {
            [Effect::CommitPreedit { text }] => assert_eq!(text, "bbbb"),
            other => panic!("{other:?}"),
        }
        let outcome = session.key('c');
        assert!(outcome.consumed);
        match outcome.effects.as_slice() {
            [Effect::Preedit { text }] => assert_eq!(text, "c"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_preedit_is_not_checked_against_the_text_around_the_caret() {
        // The composed text of a preedit is not in the document, so text
        // around the caret that does not end with it is no reason to drop it.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.event(SessionEvent::SurroundingText(Some("x".to_string())));
        session.key('a');
        let outcome = session.key('s');
        assert_eq!(outcome.status, Status::Ok);
        assert!(outcome.consumed);
        match outcome.effects.as_slice() {
            [Effect::Preedit { text }] => assert_eq!(text, "\u{e1}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_nul_key_ends_the_open_word_and_never_reaches_the_engine() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.key('i');
        let outcome = session.key('\0');
        assert!(!outcome.consumed);
        match outcome.effects.as_slice() {
            [Effect::CommitPreedit { text }] => assert_eq!(text, "vi"),
            other => panic!("{other:?}"),
        }
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn a_rule_that_disables_the_engine_closes_the_open_token() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        session.key('a');
        session.key('s');
        assert!(!session.snapshot().raw_keys.is_empty());
        session.add_app_rule(AppRule {
            name: "Editor".to_string(),
            enabled: false,
            method: None,
            preedit: false,
            reason: None,
        });
        assert!(session.snapshot().raw_keys.is_empty());
        // Backspace after the switch-off must not edit the closed token: the
        // host's `á` stays, and the key is left to the application.
        let outcome = session.backspace();
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
    }

    #[test]
    fn a_replaced_policy_keeps_the_preedit_that_a_rule_asks_for() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        session.set_app_rules(vec![AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: None,
            preedit: true,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(session.is_preedit());
        session.set_app_policy(AppPolicy::default());
        assert!(session.is_preedit(), "the rule still asks for the window");
    }

    #[test]
    fn a_mode_change_commits_the_preedit_at_once() {
        // The setter returns the commit, so the host applies it before the
        // next key, and that key's own effect is not displaced.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.key('i');
        // The host can delete now: the open preedit must not be lost.
        let effects = session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        assert_eq!(
            effects,
            vec![Effect::CommitPreedit {
                text: "vi".to_string()
            }],
            "the composed text must reach the host"
        );
        let outcome = session.key('a');
        assert!(matches!(
            outcome.effects.as_slice(),
            [Effect::Replace { .. }]
        ));
    }

    #[test]
    fn a_committed_preedit_is_not_committed_again() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        for _ in 0..3 {
            let outcome = session.event(SessionEvent::AppTextChanged);
            assert!(outcome.effects.is_empty(), "{:?}", outcome.effects);
        }
    }

    #[test]
    fn a_reset_clears_the_open_preedit_window() {
        // The host shows the preedit; a reset drops the text, so the window
        // is cleared by an empty preedit.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: false,
            preedit: true,
            surrounding_text: false,
        });
        session.key('v');
        assert_eq!(
            session.event(SessionEvent::Reset).effects,
            vec![Effect::Preedit {
                text: String::new()
            }]
        );
        assert!(session.snapshot().raw_keys.is_empty());
    }

    #[test]
    fn clearing_the_rules_commits_the_open_preedit() {
        // The rule's preedit is open; clearing the rules changes the mode to
        // inline, so the composed text is committed rather than dropped.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        session.set_app_rules(vec![AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: None,
            preedit: true,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(session.is_preedit());
        session.key('v');
        assert_eq!(
            session.clear_app_rules(),
            vec![Effect::CommitPreedit {
                text: "v".to_string()
            }]
        );
    }

    #[test]
    fn a_rule_that_stops_asking_for_a_preedit_leaves_the_list() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        let editor = |preedit| AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: None,
            preedit,
            reason: None,
        };
        session.set_app_rules(vec![editor(true)]);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(session.is_preedit());
        session.set_app_rules(vec![editor(false)]);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert!(!session.is_preedit(), "the entry of the old rule must go");
    }

    #[test]
    fn a_rule_does_not_take_over_an_entry_of_the_user_policy() {
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: false,
        });
        let policy = AppPolicy::parse("[[app]]\nname = \"Notes\"\n").expect("policy");
        session.set_app_policy(policy);
        session.set_app_rules(vec![AppRule {
            name: "Notes".to_string(),
            enabled: true,
            method: None,
            preedit: true,
            reason: None,
        }]);
        // The rule applies to the focused application; the entry was already
        // the user's, so the rule must not claim it.
        session.event(SessionEvent::FocusIn {
            app: Some("Notes".to_string()),
        });
        session.clear_app_rules();
        session.event(SessionEvent::FocusIn {
            app: Some("Notes".to_string()),
        });
        assert!(session.is_preedit(), "the user's own entry must stay");
    }

    #[test]
    fn every_operation_returns_at_most_one_effect() {
        // The C ABI records one effect per call. This drives a seeded mix of
        // keys, setters, rules and events and checks that none returns two.
        let mut session = session();
        let mut seed: u32 = 7;
        let mut next = move || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            seed >> 16
        };
        let keys = [
            'a', 's', 'w', 'v', 'i', 'e', 'o', 'd', 'j', 'x', 'f', 'r', 'z',
        ];
        let pick = |letters: &[char], n: u32| {
            letters
                .get(n as usize % letters.len())
                .copied()
                .unwrap_or('a')
        };
        for _ in 0..5_000 {
            let effects = match next() % 12 {
                0 => session.key(pick(&keys, next())).effects,
                1 => session.backspace().effects,
                2 => session.escape().effects,
                3 => session.set_capabilities(Capabilities {
                    delete_before: next() % 2 == 0,
                    preedit: next() % 3 != 0,
                    surrounding_text: next() % 2 == 0,
                }),
                4 => session.set_inline_edit(match next() % 3 {
                    0 => InlineEdit::Auto,
                    1 => InlineEdit::Always,
                    _ => InlineEdit::Never,
                }),
                5 => session.set_app_rules(vec![AppRule {
                    name: "Editor".to_string(),
                    enabled: next() % 4 != 0,
                    method: None,
                    preedit: next() % 2 == 0,
                    reason: None,
                }]),
                6 => {
                    session
                        .event(SessionEvent::FocusIn {
                            app: Some("Editor".to_string()),
                        })
                        .effects
                }
                7 => session.event(SessionEvent::FocusOut).effects,
                8 => {
                    session
                        .event(SessionEvent::SecureInput(next() % 5 == 0))
                        .effects
                }
                9 => session.event(SessionEvent::AppTextChanged).effects,
                10 => session.clear_app_rules(),
                _ => session.event(SessionEvent::Reset).effects,
            };
            assert!(effects.len() <= 1, "{effects:?}");
        }
    }

    #[test]
    fn each_commit_is_delivered_by_the_call_that_makes_it() {
        // Two letters committed by two mode switches: every call returns at
        // most one effect, so no commit waits for a later call that the host
        // might never make.
        let mut session = session();
        session.set_capabilities(Capabilities {
            delete_before: true,
            preedit: true,
            surrounding_text: true,
        });
        let mut committed = Vec::new();
        for (letter, inline) in [('v', InlineEdit::Never), ('i', InlineEdit::Never)] {
            session.set_inline_edit(inline);
            let typed = session.key(letter);
            assert_eq!(typed.effects.len(), 1, "{:?}", typed.effects);
            let switched = session.set_inline_edit(InlineEdit::Always);
            assert!(switched.len() <= 1, "{switched:?}");
            for effect in switched {
                if let Effect::CommitPreedit { text } = effect {
                    committed.push(text);
                }
            }
            session.set_inline_edit(InlineEdit::Auto);
        }
        assert_eq!(committed, vec!["v".to_string(), "i".to_string()]);
    }

    #[test]
    fn a_session_created_disabled_stays_disabled_without_a_rule() {
        // The base setting is the session's, not a constant: a focus change
        // with no rule must not switch the engine on.
        let mut session = Session::new(Options {
            enabled: false,
            ..Options::default()
        });
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        let outcome = session.key('a');
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
    }

    #[test]
    fn a_rule_can_switch_the_engine_off() {
        let mut session = session();
        session.set_app_rules(vec![AppRule {
            name: "Game".to_string(),
            enabled: false,
            method: None,
            preedit: false,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("Game".to_string()),
        });
        let outcome = session.key('a');
        assert!(!outcome.consumed);
        assert!(outcome.effects.is_empty());
    }

    #[test]
    fn the_method_goes_back_when_the_focus_leaves_the_application() {
        let mut session = session();
        session.set_app_rules(vec![AppRule {
            name: "Game".to_string(),
            enabled: true,
            method: Some(Method::Vni),
            preedit: false,
            reason: None,
        }]);
        session.event(SessionEvent::FocusIn {
            app: Some("Game".to_string()),
        });
        assert_eq!(session.engine().options().method, Method::Vni);
        session.event(SessionEvent::FocusIn {
            app: Some("Editor".to_string()),
        });
        assert_eq!(session.engine().options().method, Method::Telex);
    }

    #[test]
    fn an_application_can_be_added_to_the_policy() {
        let mut policy = AppPolicy::default();
        policy.add_app("  Editor  ", Some("rewrites the text"));
        policy.add_app("editor", None);
        assert_eq!(policy.entries().len(), 1);
        assert!(policy.requires_preedit("EDITOR"));
        assert_eq!(
            policy
                .entries()
                .first()
                .and_then(|entry| entry.reason.clone()),
            None
        );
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
