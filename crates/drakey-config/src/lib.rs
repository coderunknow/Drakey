//! The Drakey configuration file, schema version 1.
//!
//! One file holds the settings of the engine and the rules that depend on
//! the application in focus (`docs/planning/14-roadmap.md` T-201 and T-202):
//!
//! ```toml
//! schema = 1
//!
//! method = "telex"
//! tone_style = "old"
//! inline_edit = "auto"
//! unicode = "nfc"
//! max_token_chars = 32
//!
//! [[app]]
//! name = "Some Editor"
//! preedit = true
//! reason = "rewrites the text after a commit"
//!
//! [[app]]
//! name = "Some Terminal"
//! enabled = false
//! ```
//!
//! The file is read with the dependency-free TOML reader of `drakey-methods`.
//! A file of a newer schema version is read with the defaults and a warning
//! ([`Config::load`], ADR-0012); an older or unknown one is refused by [`Config::parse`].
//! An unknown field is an error: a typo in a setting must not be silently ignored.
//!
//! The rules are data, never code: an application is matched by name,
//! case-insensitively, and the list is user-owned.

use std::collections::BTreeMap;
use std::fmt;

use drakey_core::{Method, Options, ToneStyle, UnicodeForm};
use drakey_methods::toml::Value;
use drakey_session::{AppPolicy, InlineEdit};

/// The rule of one application, as the configuration file describes it.
///
/// The type lives in the session crate, because the session is what applies
/// it; the configuration file only fills it in.
pub use drakey_session::AppRule;
pub mod macros;
pub use macros::parse_macros;

/// The schema version this loader reads.
pub const SCHEMA_VERSION: i64 = 1;

/// A problem in a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// A named set of settings.
///
/// A profile is a small overlay on the settings of the file: it changes the
/// method, the tone style, the inline policy, the Unicode form or the token
/// limit, and it may add per-application rules. The rules of the profile win
/// over the rules of the file for the same application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The name of the profile; it is matched case-insensitively.
    pub name: String,
    /// The input method, if the profile changes it. A custom method id uses
    /// `Method::Telex` as the fallback while its method file is resolved.
    pub method: Option<Method>,
    /// The id of a custom method, if the profile's `method` names one.
    pub method_id: Option<String>,
    /// The method file, if the profile changes it.
    ///
    /// A profile that names a method file replaces the method source in the
    /// base configuration; a profile that names a built-in or custom method
    /// also clears the base method file. Only one source is active at a time.
    pub method_file: Option<String>,
    /// The tone style, if the profile changes it.
    pub tone_style: Option<ToneStyle>,
    /// The inline policy, if the profile changes it.
    pub inline_edit: Option<InlineEdit>,
    /// The Unicode form, if the profile changes it.
    pub unicode: Option<UnicodeForm>,
    /// The token limit, if the profile changes it.
    pub max_token_chars: Option<usize>,
    /// The per-application rules of the profile.
    pub rules: Vec<AppRule>,
}

/// A configuration file as read by [`Config::load`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The settings to use.
    pub config: Config,
    /// Notes for the user, such as a newer schema read with the defaults.
    pub warnings: Vec<String>,
}

/// A configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The schema version of the file.
    pub schema: i64,
    /// The input method.
    pub method: Method,
    /// Where the tone mark is written.
    pub tone_style: ToneStyle,
    /// When the session may edit the text inline.
    pub inline_edit: InlineEdit,
    /// The Unicode form of the composed text.
    pub unicode: UnicodeForm,
    /// The maximum number of raw keys in one token.
    pub max_token_chars: usize,
    /// The method file the engine should read, if the file names one.
    ///
    /// The path is relative to the directory of the configuration file, so a
    /// configuration and the methods it uses can travel together.
    pub method_file: Option<String>,
    /// The directory of method files, relative to the configuration file.
    ///
    /// `drakey methods --config` lists and checks every `*.toml` file in it.
    /// Only the top level may set it: a profile names one method file, not a
    /// directory of them.
    pub method_dir: Option<String>,
    /// The id of a method file, when the top-level or selected profile's `method`
    /// names no built-in method.
    ///
    /// The `type` command uses the file that defines the id, found in `method_dir`
    /// or in the `methods` directory beside the configuration file. `method` keeps
    /// the built-in fallback in that case.
    pub method_id: Option<String>,
    /// The rules that depend on the application in focus.
    pub rules: Vec<AppRule>,
    /// The named sets of settings.
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    fn default() -> Self {
        let options = Options::default();
        Config {
            schema: SCHEMA_VERSION,
            method: options.method,
            tone_style: options.tone_style,
            inline_edit: InlineEdit::Auto,
            unicode: options.unicode,
            max_token_chars: options.max_token_chars,
            method_file: None,
            method_dir: None,
            method_id: None,
            rules: Vec::new(),
            profiles: Vec::new(),
        }
    }
}

impl Config {
    /// Reads a configuration file.
    ///
    /// ```toml
    /// schema = 1
    /// method = "vni"
    ///
    /// [[app]]
    /// name = "Editor"
    /// preedit = true
    /// ```
    pub fn parse(text: &str) -> Result<Config, Error> {
        let document = drakey_methods::toml::parse(text).map_err(|error| Error {
            message: format!("invalid TOML: {error}"),
        })?;
        let mut config = Config::default();
        // The schema comes first: a file of an unknown version is refused
        // instead of being read with the wrong meaning.
        let schema = document
            .get("schema")
            .and_then(Value::as_integer)
            .ok_or_else(|| Error {
                message: "the file must set 'schema = 1'".to_string(),
            })?;
        if schema != SCHEMA_VERSION {
            return Err(Error {
                message: format!(
                    "unsupported schema version {schema}; this loader reads version {SCHEMA_VERSION}"
                ),
            });
        }
        config.schema = schema;
        for (key, value) in &document {
            match key.as_str() {
                "schema" => {}
                "method" => {
                    let (method, id) = top_method_of(value)?;
                    config.method = method;
                    config.method_id = id;
                }
                "tone_style" => config.tone_style = tone_style_of(value)?,
                "inline_edit" => config.inline_edit = inline_edit_of(value)?,
                "unicode" => config.unicode = unicode_of(value)?,
                "max_token_chars" => config.max_token_chars = token_limit_of(value)?,
                "method_file" => config.method_file = Some(path_of("method_file", value)?),
                "method_dir" => config.method_dir = Some(path_of("method_dir", value)?),
                "app" => config.rules = rules_of(value)?,
                "profile" => config.profiles = profiles_of(value)?,
                other => {
                    return Err(Error {
                        message: format!("unknown field {other:?} in the configuration"),
                    });
                }
            }
        }
        Ok(config)
    }

    /// Read a configuration file, as the tools do.
    ///
    /// A file of a newer schema version is not refused: it is read with the
    /// defaults, and the warning says so (ADR-0012). Everything else is read
    /// exactly as [`Config::parse`] reads it.
    pub fn load(text: &str) -> Result<Loaded, Error> {
        // The schema is read before the rest, so a newer file with keys this
        // version cannot read still gets the defaults and the warning.
        if let Some(schema) = schema_version_of(text) {
            if schema > SCHEMA_VERSION {
                return Ok(Loaded {
                    config: Config::default(),
                    warnings: vec![format!(
                        "schema version {schema} is newer than {SCHEMA_VERSION}; the defaults are used"
                    )],
                });
            }
        }
        Ok(Loaded {
            config: Config::parse(text)?,
            warnings: Vec::new(),
        })
    }

    /// The engine options described by the file.
    #[must_use]
    pub fn options(&self) -> Options {
        Options {
            method: self.method,
            tone_style: self.tone_style,
            unicode: self.unicode,
            max_token_chars: self.max_token_chars,
            ..Options::default()
        }
    }

    /// The preedit list for the session, built from the rules.
    ///
    /// Only the applications that asked for a preedit window are on the
    /// list; the other rules change the method or switch the engine off.
    #[must_use]
    pub fn app_policy(&self) -> AppPolicy {
        let mut policy = AppPolicy::default();
        for rule in &self.rules {
            if rule.preedit {
                policy.add_app(&rule.name, rule.reason.as_deref());
            }
        }
        policy
    }

    /// The rule for an application, if there is one.
    ///
    /// The name is matched case-insensitively, like every application name in
    /// Drakey.
    #[must_use]
    pub fn rule_for(&self, app: &str) -> Option<&AppRule> {
        let wanted = app.trim().to_lowercase();
        self.rules
            .iter()
            .find(|rule| rule.name.to_lowercase() == wanted)
    }

    /// The profile with that name, if there is one.
    ///
    /// The name is matched case-insensitively, like every name in Drakey.
    #[must_use]
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        let wanted = name.trim().to_lowercase();
        self.profiles
            .iter()
            .find(|profile| profile.name.to_lowercase() == wanted)
    }

    /// The settings of the file with a profile applied.
    ///
    /// The profile changes the settings it names and leaves the others alone. A
    /// custom method id replaces both the base method file and base method id; it
    /// must resolve under the same method directory rules as the base method.
    /// Its rules are added to the rules of the file and win for the same
    /// application. An unknown profile is an error: a profile that is asked
    /// for by name and does not exist must not be ignored.
    pub fn with_profile(&self, name: &str) -> Result<Config, Error> {
        let profile = self.profile(name).ok_or_else(|| Error {
            message: format!("unknown profile {name:?}"),
        })?;
        let mut config = self.clone();
        if let Some(method) = profile.method {
            config.method = method;
            // A profile method replaces the base method source. For a custom
            // id, the loader fallback is Telex until the file is resolved.
            config.method_file = None;
            config.method_id = profile.method_id.clone();
        }
        if let Some(path) = &profile.method_file {
            config.method_file = Some(path.clone());
            // A profile names a file by path: an id of the file is not
            // inherited, so the file is found by its path.
            config.method_id = None;
        }
        if let Some(style) = profile.tone_style {
            config.tone_style = style;
        }
        if let Some(policy) = profile.inline_edit {
            config.inline_edit = policy;
        }
        if let Some(form) = profile.unicode {
            config.unicode = form;
        }
        if let Some(limit) = profile.max_token_chars {
            config.max_token_chars = limit;
        }
        for rule in &profile.rules {
            config
                .rules
                .retain(|old| !old.name.eq_ignore_ascii_case(&rule.name));
            config.rules.push(rule.clone());
        }
        Ok(config)
    }
}

/// The method of a value.
fn method_of(value: &Value) -> Result<Method, Error> {
    let name = value.as_str().ok_or_else(|| Error {
        message: "'method' must be a string".to_string(),
    })?;
    Method::parse(name).ok_or_else(|| Error {
        message: format!("unknown method {name:?}"),
    })
}

/// The top-level `method`: a built-in name, or the id of a method file.
///
/// An id is made of lowercase letters, digits, `-` and `_`. Whether a file
/// defines it is checked where the file is read, not here.
fn top_method_of(value: &Value) -> Result<(Method, Option<String>), Error> {
    let name = value.as_str().ok_or_else(|| Error {
        message: "'method' must be a string".to_string(),
    })?;
    if let Some(method) = Method::parse(name) {
        return Ok((method, None));
    }
    // The rule of the method loader, so an id that one reads, the other reads.
    if !is_method_id(name) {
        return Err(Error {
            message: format!(
                "unknown method {name:?}: a method id starts with a lowercase letter or a digit and uses lowercase letters, digits, '-' and '_'"
            ),
        });
    }
    Ok((Method::Telex, Some(name.to_string())))
}

/// The tone style of a value.
fn tone_style_of(value: &Value) -> Result<ToneStyle, Error> {
    let name = value.as_str().ok_or_else(|| Error {
        message: "'tone_style' must be a string".to_string(),
    })?;
    ToneStyle::parse(name).ok_or_else(|| Error {
        message: format!("unknown tone style {name:?}"),
    })
}

/// The inline policy of a value.
fn inline_edit_of(value: &Value) -> Result<InlineEdit, Error> {
    let name = value.as_str().ok_or_else(|| Error {
        message: "'inline_edit' must be a string".to_string(),
    })?;
    InlineEdit::parse(name).ok_or_else(|| Error {
        message: format!("unknown inline-edit policy {name:?}"),
    })
}

/// The Unicode form of a value.
fn unicode_of(value: &Value) -> Result<UnicodeForm, Error> {
    let name = value.as_str().ok_or_else(|| Error {
        message: "'unicode' must be a string".to_string(),
    })?;
    UnicodeForm::parse(name).ok_or_else(|| Error {
        message: format!("unknown Unicode form {name:?}"),
    })
}

/// The path of a value.
fn path_of(key: &str, value: &Value) -> Result<String, Error> {
    let path = value.as_str().ok_or_else(|| Error {
        message: format!("'{key}' must be a string"),
    })?;
    let path = path.trim();
    if path.is_empty() {
        return Err(Error {
            message: format!("'{key}' must not be empty"),
        });
    }
    Ok(path.to_string())
}

/// The token limit of a value.
fn token_limit_of(value: &Value) -> Result<usize, Error> {
    let number = value.as_integer().ok_or_else(|| Error {
        message: "'max_token_chars' must be an integer".to_string(),
    })?;
    if !(1..=256).contains(&number) {
        return Err(Error {
            message: format!("'max_token_chars' must be between 1 and 256, got {number}"),
        });
    }
    usize::try_from(number).map_err(|_| Error {
        message: format!("'max_token_chars' is too large: {number}"),
    })
}

/// The profiles of a value.
fn profiles_of(value: &Value) -> Result<Vec<Profile>, Error> {
    let items = value.as_array().ok_or_else(|| Error {
        message: "'profile' must be an array of tables".to_string(),
    })?;
    let mut profiles = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for item in items {
        let table = item.as_table().ok_or_else(|| Error {
            message: "every entry of 'profile' must be a table".to_string(),
        })?;
        let profile = profile_of(table)?;
        if !names.insert(profile.name.to_lowercase()) {
            return Err(Error {
                message: format!(
                    "duplicate profile name {:?} (names are case-insensitive)",
                    profile.name
                ),
            });
        }
        profiles.push(profile);
    }
    Ok(profiles)
}

/// One profile.
fn profile_of(table: &BTreeMap<String, Value>) -> Result<Profile, Error> {
    for key in table.keys() {
        if !matches!(
            key.as_str(),
            "name"
                | "method"
                | "method_file"
                | "tone_style"
                | "inline_edit"
                | "unicode"
                | "max_token_chars"
                | "app"
        ) {
            return Err(Error {
                message: format!("unknown field {key:?} in a 'profile' entry"),
            });
        }
    }
    let name = table
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error {
            message: "every entry of 'profile' needs a 'name'".to_string(),
        })?
        .trim()
        .to_string();
    if name.is_empty() {
        return Err(Error {
            message: "the name of a 'profile' entry must not be empty".to_string(),
        });
    }
    let (method, method_id) = match table.get("method") {
        Some(value) => {
            let (method, id) = top_method_of(value)?;
            (Some(method), id)
        }
        None => (None, None),
    };
    let method_file = match table.get("method_file") {
        Some(value) => Some(path_of("method_file", value)?),
        None => None,
    };
    if method.is_some() && method_file.is_some() {
        return Err(Error {
            message: "a 'profile' entry names a method or a method file, not both".to_string(),
        });
    }
    let tone_style = match table.get("tone_style") {
        Some(value) => Some(tone_style_of(value)?),
        None => None,
    };
    let inline_edit = match table.get("inline_edit") {
        Some(value) => Some(inline_edit_of(value)?),
        None => None,
    };
    let unicode = match table.get("unicode") {
        Some(value) => Some(unicode_of(value)?),
        None => None,
    };
    let max_token_chars = match table.get("max_token_chars") {
        Some(value) => Some(token_limit_of(value)?),
        None => None,
    };
    let rules = match table.get("app") {
        Some(value) => rules_of(value)?,
        None => Vec::new(),
    };
    Ok(Profile {
        name,
        method,
        method_id,
        method_file,
        tone_style,
        inline_edit,
        unicode,
        max_token_chars,
        rules,
    })
}

/// The per-application rules of a value.
fn rules_of(value: &Value) -> Result<Vec<AppRule>, Error> {
    let items = value.as_array().ok_or_else(|| Error {
        message: "'app' must be an array of tables".to_string(),
    })?;
    let mut rules = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for item in items {
        let table = item.as_table().ok_or_else(|| Error {
            message: "every entry of 'app' must be a table".to_string(),
        })?;
        let rule = rule_of(table)?;
        if !names.insert(rule.name.to_lowercase()) {
            return Err(Error {
                message: format!(
                    "duplicate application rule name {:?} (names are case-insensitive)",
                    rule.name
                ),
            });
        }
        rules.push(rule);
    }
    Ok(rules)
}

/// One per-application rule.
fn rule_of(table: &BTreeMap<String, Value>) -> Result<AppRule, Error> {
    for key in table.keys() {
        if !matches!(
            key.as_str(),
            "name" | "enabled" | "method" | "preedit" | "reason"
        ) {
            return Err(Error {
                message: format!("unknown field {key:?} in an 'app' entry"),
            });
        }
    }
    let name = table
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error {
            message: "every entry of 'app' needs a 'name'".to_string(),
        })?
        .trim()
        .to_string();
    if name.is_empty() {
        return Err(Error {
            message: "the name of an 'app' entry must not be empty".to_string(),
        });
    }
    let enabled = match table.get("enabled") {
        Some(value) => value.as_boolean().ok_or_else(|| Error {
            message: "'enabled' must be a boolean".to_string(),
        })?,
        None => true,
    };
    let method = match table.get("method") {
        Some(value) => Some(method_of(value)?),
        None => None,
    };
    let preedit = match table.get("preedit") {
        Some(value) => value.as_boolean().ok_or_else(|| Error {
            message: "'preedit' must be a boolean".to_string(),
        })?,
        None => false,
    };
    let reason = match table.get("reason") {
        Some(value) => Some(
            value
                .as_str()
                .ok_or_else(|| Error {
                    message: "'reason' of an 'app' rule must be a string".to_string(),
                })?
                .to_string(),
        ),
        None => None,
    };
    Ok(AppRule {
        name,
        enabled,
        method,
        preedit,
        reason,
    })
}

/// The `schema` of a file, read before the file is parsed in full.
fn schema_version_of(text: &str) -> Option<i64> {
    drakey_methods::toml::parse(text)
        .ok()?
        .get("schema")
        .and_then(Value::as_integer)
}

/// The id rule of a method file, shared with the method loader.
fn is_method_id(id: &str) -> bool {
    drakey_methods::is_valid_method_id(id)
}

#[cfg(test)]
mod tests {
    use super::{AppRule, Config, SCHEMA_VERSION};
    use drakey_core::{Method, ToneStyle, UnicodeForm};
    use drakey_session::InlineEdit;

    #[test]
    fn a_full_file_is_read() {
        let config = Config::parse(
            "schema = 1\n\
             method = \"vni\"\n\
             tone_style = \"new\"\n\
             inline_edit = \"never\"\n\
             unicode = \"nfd\"\n\
             max_token_chars = 16\n\
             \n\
             [[app]]\n\
             name = \"Editor\"\n\
             preedit = true\n\
             reason = \"rewrites the text\"\n",
        )
        .expect("the file is valid");
        assert_eq!(config.schema, SCHEMA_VERSION);
        assert_eq!(config.method, Method::Vni);
        assert_eq!(config.tone_style, ToneStyle::New);
        assert_eq!(config.inline_edit, InlineEdit::Never);
        assert_eq!(config.unicode, UnicodeForm::Nfd);
        assert_eq!(config.max_token_chars, 16);
        assert_eq!(config.rules.len(), 1);
        let rule = config.rules.first().expect("the rule is there");
        assert_eq!(rule.name, "Editor");
        assert!(rule.preedit);
        assert!(rule.enabled);
        assert_eq!(rule.method, None);
    }

    #[test]
    fn an_empty_file_keeps_the_defaults() {
        let config = Config::parse("schema = 1\n").expect("the file is valid");
        assert_eq!(config.method, Method::Telex);
        assert_eq!(config.tone_style, ToneStyle::Old);
        assert_eq!(config.inline_edit, InlineEdit::Auto);
        assert_eq!(config.unicode, UnicodeForm::Nfc);
        assert!(config.rules.is_empty());
    }

    #[test]
    fn a_missing_schema_is_refused() {
        let error = Config::parse("method = \"telex\"\n").expect_err("the file is refused");
        assert!(
            error.message.contains("schema"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn an_unknown_schema_is_refused() {
        let error = Config::parse("schema = 2\n").expect_err("the file is refused");
        assert!(
            error.message.contains("schema version"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let error =
            Config::parse("schema = 1\nmothod = \"telex\"\n").expect_err("the file is refused");
        assert!(
            error.message.contains("mothod"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn a_profile_changes_the_settings() {
        let config = Config::parse(
            "schema = 1\n\
             method = \"telex\"\n\
             \n\
             [[profile]]\n\
             name = \"vni\"\n\
             method = \"vni\"\n\
             max_token_chars = 12\n",
        )
        .expect("the file is valid");
        let profile = config.profile("VNI").expect("the profile is found");
        assert_eq!(profile.method, Some(Method::Vni));
        let applied = config.with_profile("vni").expect("the profile is applied");
        assert_eq!(applied.method, Method::Vni);
        assert_eq!(applied.max_token_chars, 12);
        // The settings the profile does not name stay as they are.
        assert_eq!(applied.tone_style, config.tone_style);
    }

    #[test]
    fn a_profile_can_select_a_custom_method_id_and_replace_the_base_source() {
        let config = Config::parse(
            "schema = 1\nmethod_file = \"base.toml\"\n\
             [[profile]]\nname = \"custom\"\nmethod = \"ascii-check\"\n",
        )
        .expect("the file is valid");
        let profile = config.profile("custom").expect("the profile is found");
        assert_eq!(profile.method_id.as_deref(), Some("ascii-check"));
        let applied = config
            .with_profile("custom")
            .expect("the profile is applied");
        assert_eq!(applied.method, Method::Telex);
        assert_eq!(applied.method_id.as_deref(), Some("ascii-check"));
        assert_eq!(applied.method_file, None);
    }

    #[test]
    fn a_profile_can_add_rules() {
        let config = Config::parse(
            "schema = 1\n\
             \n\
             [[app]]\n\
             name = \"Editor\"\n\
             preedit = true\n\
             \n\
             [[profile]]\n\
             name = \"terminal\"\n\
             \n\
             [[profile.app]]\n\
             name = \"Terminal\"\n\
             enabled = false\n",
        )
        .expect("the file is valid");
        let applied = config
            .with_profile("terminal")
            .expect("the profile is applied");
        assert_eq!(applied.rules.len(), 2);
        let rule = applied.rule_for("terminal").expect("the rule is found");
        assert!(!rule.enabled);
    }

    #[test]
    fn an_unknown_profile_is_refused() {
        let config = Config::parse("schema = 1\n").expect("the file is valid");
        let error = config
            .with_profile("nope")
            .expect_err("the profile is refused");
        assert!(
            error.message.contains("nope"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn a_profile_with_an_unknown_field_is_refused() {
        let error = Config::parse(
            "schema = 1\n\
             \n\
             [[profile]]\n\
             name = \"x\"\n\
             mothod = \"vni\"\n",
        )
        .expect_err("the file is refused");
        assert!(
            error.message.contains("mothod"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn a_profile_without_a_name_is_refused() {
        let error = Config::parse("schema = 1\n\n[[profile]]\nmethod = \"vni\"\n")
            .expect_err("the file is refused");
        assert!(
            error.message.contains("name"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn an_unknown_method_name_is_a_method_id() {
        let config = Config::parse("schema = 1\nmethod = \"telexs\"\n").expect("the id is valid");
        assert_eq!(config.method_id.as_deref(), Some("telexs"));
    }

    #[test]
    fn an_invalid_method_id_is_refused() {
        let error = Config::parse("schema = 1\nmethod = \"Telex Pro\"\n").expect_err("refused");
        assert!(error.message.contains("method id"), "{}", error.message);
    }

    #[test]
    fn a_method_id_obeys_the_loader_rule() {
        // The loader allows a digit to start an id and refuses a leading '-'.
        assert!(Config::parse("schema = 1\nmethod = \"2fast\"\n").is_ok());
        assert!(Config::parse("schema = 1\nmethod = \"-mine\"\n").is_err());
        let long = "a".repeat(65);
        assert!(Config::parse(&format!("schema = 1\nmethod = \"{long}\"\n")).is_ok());
    }

    #[test]
    fn a_profile_with_a_method_file_does_not_inherit_the_id() {
        let text = "schema = 1\nmethod = \"mine\"\n[[profile]]\nname = \"other\"\nmethod_file = \"other.toml\"\n";
        let config = Config::parse(text).expect("config");
        let applied = config.with_profile("other").expect("profile");
        assert_eq!(applied.method_file.as_deref(), Some("other.toml"));
        assert_eq!(applied.method_id, None);
    }

    #[test]
    fn a_non_string_reason_is_refused() {
        let text = "schema = 1\n[[app]]\nname = \"Editor\"\nreason = 3\n";
        let error = Config::parse(text).expect_err("refused");
        assert!(error.message.contains("reason"), "{}", error.message);
    }

    #[test]
    fn a_newer_schema_is_read_as_defaults_even_when_the_rest_does_not_parse() {
        // A string key this version does not know, and an app entry whose name
        // is not a string: both would be refused by this version's reader.
        let text = "schema = 2\nnew_key = \"x\"\n[[app]]\nname = 5\n";
        let loaded = Config::load(text).expect("loaded");
        assert_eq!(loaded.config.method, Method::Telex);
        assert_eq!(loaded.warnings.len(), 1);
    }

    #[test]
    fn a_profile_naming_a_built_in_clears_the_method_id() {
        let text = "schema = 1\nmethod = \"mine\"\n[[profile]]\nname = \"vni\"\nmethod = \"vni\"\n";
        let config = Config::parse(text).expect("config");
        assert_eq!(config.method_id.as_deref(), Some("mine"));
        let applied = config.with_profile("vni").expect("profile");
        assert_eq!(applied.method, Method::Vni);
        assert_eq!(applied.method_id, None);
    }

    #[test]
    fn a_newer_schema_is_read_with_the_defaults_and_a_warning() {
        let loaded = Config::load("schema = 2\nmethod = \"vni\"\nnew_field = 1\n").expect("read");
        assert_eq!(loaded.config, Config::default());
        assert_eq!(loaded.warnings.len(), 1);
        assert!(
            loaded
                .warnings
                .first()
                .is_some_and(|w| w.contains("schema version 2")),
            "{:?}",
            loaded.warnings
        );
    }

    #[test]
    fn a_current_schema_loads_without_warnings() {
        let loaded = Config::load("schema = 1\nmethod = \"viqr\"\n").expect("read");
        assert_eq!(loaded.config.method, Method::Viqr);
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn the_rules_are_matched_case_insensitively() {
        let config = Config::parse(
            "schema = 1\n\
             \n\
             [[app]]\n\
             name = \"Editor\"\n\
             enabled = false\n\
             method = \"vni\"\n",
        )
        .expect("the file is valid");
        let rule = config.rule_for("EDITOR").expect("the rule is found");
        assert!(!rule.enabled);
        assert_eq!(rule.method, Some(Method::Vni));
        assert!(config.rule_for("other").is_none());
    }

    #[test]
    fn the_preedit_list_comes_from_the_rules() {
        let config = Config::parse(
            "schema = 1\n\
             \n\
             [[app]]\n\
             name = \"Editor\"\n\
             preedit = true\n",
        )
        .expect("the file is valid");
        let policy = config.app_policy();
        assert!(policy.requires_preedit("editor"));
        assert!(!policy.requires_preedit("other"));
    }

    #[test]
    fn the_options_follow_the_file() {
        let config = Config::parse("schema = 1\nmethod = \"viqr\"\nmax_token_chars = 8\n")
            .expect("the file is valid");
        let options = config.options();
        assert_eq!(options.method, Method::Viqr);
        assert_eq!(options.max_token_chars, 8);
    }

    #[test]
    fn a_rule_needs_a_name() {
        let error = Config::parse("schema = 1\n\n[[app]]\npreedit = true\n")
            .expect_err("the file is refused");
        assert!(
            error.message.contains("name"),
            "message was {:?}",
            error.message
        );
    }

    #[test]
    fn duplicate_application_rules_are_rejected_case_insensitively() {
        let text = "schema = 1\n[[app]]\nname = \"Editor\"\n[[app]]\nname = \"editor\"\n";
        let error = Config::parse(text).expect_err("ambiguous app rules must fail");
        assert!(error.message.contains("duplicate application rule"));
    }

    #[test]
    fn duplicate_profile_names_are_rejected_case_insensitively() {
        let text = "schema = 1\n[[profile]]\nname = \"Work\"\n[[profile]]\nname = \"work\"\n";
        let error = Config::parse(text).expect_err("ambiguous profiles must fail");
        assert!(error.message.contains("duplicate profile name"));
    }

    #[test]
    fn duplicate_application_rules_inside_a_profile_are_rejected() {
        let text = "schema = 1\n[[profile]]\nname = \"work\"\n[[profile.app]]\nname = \"Editor\"\n[[profile.app]]\nname = \"editor\"\n";
        let error = Config::parse(text).expect_err("ambiguous profile rules must fail");
        assert!(error.message.contains("duplicate application rule"));
    }

    #[test]
    fn the_default_config_has_no_rules() {
        let config = Config::default();
        assert_eq!(config.schema, SCHEMA_VERSION);
        assert!(config.rules.is_empty());
        assert_eq!(config.rules.first(), None);
        let rule = AppRule {
            name: "Editor".to_string(),
            enabled: true,
            method: None,
            preedit: false,
            reason: None,
        };
        assert_eq!(rule.name, "Editor");
    }
}
