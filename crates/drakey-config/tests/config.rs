//! The configuration file drives the engine and the session.
//!
//! These tests read the file the way an adapter does: the settings become
//! engine options, the application rules become the preedit list and the
//! per-application overrides.

use drakey_config::Config;
use drakey_core::{Method, Options, ToneStyle, UnicodeForm};
use drakey_session::{Capabilities, InlineEdit, Session, SessionEvent};

/// The configuration file that ships with the project.
const SHIPPED: &str = include_str!("../../../data/config/drakey.toml");

#[test]
fn the_shipped_file_is_valid() {
    let config = Config::parse(SHIPPED).expect("the shipped file is valid");
    assert_eq!(config.schema, 1);
    assert_eq!(config.method, Method::Telex);
    assert_eq!(config.tone_style, ToneStyle::Old);
    assert_eq!(config.inline_edit, InlineEdit::Auto);
    assert_eq!(config.unicode, UnicodeForm::Nfc);
}

#[test]
fn the_settings_become_engine_options() {
    let config = Config::parse("schema = 1\nmethod = \"vni\"\nmax_token_chars = 12\n")
        .expect("the file is valid");
    let options: Options = config.options();
    assert_eq!(options.method, Method::Vni);
    assert_eq!(options.max_token_chars, 12);
    assert!(options.enabled);
}

#[test]
fn an_application_rule_overrides_the_method() {
    let config = Config::parse(
        "schema = 1\n\
         method = \"telex\"\n\
         \n\
         [[app]]\n\
         name = \"Terminal\"\n\
         method = \"vni\"\n",
    )
    .expect("the file is valid");
    let rule = config.rule_for("terminal").expect("the rule is found");
    assert_eq!(rule.method, Some(Method::Vni));
    assert!(rule.enabled);
}

#[test]
fn an_application_can_switch_the_engine_off() {
    let config = Config::parse(
        "schema = 1\n\
         \n\
         [[app]]\n\
         name = \"Game\"\n\
         enabled = false\n",
    )
    .expect("the file is valid");
    let rule = config.rule_for("Game").expect("the rule is found");
    assert!(!rule.enabled);
}

#[test]
fn the_preedit_list_is_built_from_the_rules() {
    let config = Config::parse(
        "schema = 1\n\
         \n\
         [[app]]\n\
         name = \"Editor\"\n\
         preedit = true\n\
         reason = \"rewrites the text\"\n",
    )
    .expect("the file is valid");
    let policy = config.app_policy();
    assert!(policy.requires_preedit("EDITOR"));
    assert!(!policy.requires_preedit("Terminal"));
    let entry = policy.entries().first().expect("the entry is on the list");
    assert_eq!(entry.name, "Editor");
    assert_eq!(entry.reason.as_deref(), Some("rewrites the text"));
}

#[test]
fn a_rule_changes_the_session() {
    let config = Config::parse(
        "schema = 1\n\
         method = \"telex\"\n\
         \n\
         [[app]]\n\
         name = \"Editor\"\n\
         method = \"vni\"\n\
         preedit = true\n",
    )
    .expect("the file is valid");
    let mut session = Session::new(config.options());
    session.set_capabilities(Capabilities {
        delete_before: true,
        preedit: true,
        surrounding_text: false,
    });
    session.set_app_rules(config.rules.clone());
    session.event(SessionEvent::FocusIn {
        app: Some("editor".to_string()),
    });
    // The application is on the preedit list now, and the method changed.
    assert!(session.is_preedit());
    assert_eq!(session.engine().options().method, Method::Vni);
}

#[test]
fn a_profile_changes_the_settings_of_the_file() {
    let config = Config::parse(
        "schema = 1\n\
         method = \"telex\"\n\
         \n\
         [[profile]]\n\
         name = \"vni\"\n\
         method = \"vni\"\n",
    )
    .expect("the file is valid");
    let applied = config.with_profile("VNI").expect("the profile is applied");
    assert_eq!(applied.method, Method::Vni);
    let options: Options = applied.options();
    assert_eq!(options.method, Method::Vni);
}

#[test]
fn an_unknown_profile_is_refused() {
    let config = Config::parse(SHIPPED).expect("the shipped file is valid");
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
fn the_shipped_file_has_a_profile() {
    let config = Config::parse(SHIPPED).expect("the shipped file is valid");
    assert_eq!(config.profiles.len(), 1);
    let applied = config.with_profile("vni").expect("the profile is applied");
    assert_eq!(applied.method, Method::Vni);
}

#[test]
fn a_file_without_a_schema_is_refused() {
    let error = Config::parse("method = \"telex\"\n").expect_err("the file is refused");
    assert!(error.message.contains("schema"));
}

#[test]
fn a_file_of_a_newer_schema_is_refused() {
    let error = Config::parse("schema = 99\n").expect_err("the file is refused");
    assert!(error.message.contains("99"));
}

#[test]
fn the_file_may_name_the_method_file() {
    let config = Config::parse(
        "schema = 1\n\
         method = \"telex\"\n\
         method_file = \"methods/mine.toml\"\n",
    )
    .expect("the file is valid");
    assert_eq!(
        config.method_file.as_deref(),
        Some("methods/mine.toml"),
        "the method file is remembered"
    );
}

#[test]
fn the_file_may_name_a_method_directory() {
    let config =
        Config::parse("schema = 1\nmethod_dir = \"methods\"\n").expect("the file is valid");
    assert_eq!(config.method_dir.as_deref(), Some("methods"));
    assert_eq!(config.method_file, None, "a directory is not a file");
}

#[test]
fn an_empty_method_directory_is_refused() {
    let error =
        Config::parse("schema = 1\nmethod_dir = \"  \"\n").expect_err("the file is refused");
    assert!(
        error.message.contains("method_dir"),
        "message was {:?}",
        error.message
    );
}

#[test]
fn a_profile_cannot_name_a_method_directory() {
    // A profile names one method file; a directory of them belongs to the file.
    let error = Config::parse(
        "schema = 1\n\
         [[profile]]\n\
         name = \"mine\"\n\
         method_dir = \"methods\"\n",
    )
    .expect_err("the profile is refused");
    assert!(
        error.message.contains("method_dir"),
        "message was {:?}",
        error.message
    );
}

#[test]
fn an_empty_method_file_is_refused() {
    let error =
        Config::parse("schema = 1\nmethod_file = \"  \"\n").expect_err("the file is refused");
    assert!(
        error.message.contains("method_file"),
        "message was {:?}",
        error.message
    );
}

#[test]
fn a_profile_that_names_a_method_replaces_the_method_file() {
    let config = Config::parse(
        "schema = 1\n\
         method_file = \"methods/mine.toml\"\n\
         \n\
         [[profile]]\n\
         name = \"vni\"\n\
         method = \"vni\"\n",
    )
    .expect("the file is valid");
    let applied = config.with_profile("vni").expect("the profile is applied");
    assert_eq!(applied.method, Method::Vni);
    assert_eq!(
        applied.method_file, None,
        "only one method is active at a time"
    );
}

#[test]
fn a_profile_may_name_a_method_file() {
    let config = Config::parse(
        "schema = 1\n\
         method = \"telex\"\n\
         \n\
         [[profile]]\n\
         name = \"mine\"\n\
         method_file = \"methods/mine.toml\"\n",
    )
    .expect("the file is valid");
    let applied = config.with_profile("mine").expect("the profile is applied");
    assert_eq!(
        applied.method_file.as_deref(),
        Some("methods/mine.toml"),
        "the profile brings its own method file"
    );
}

#[test]
fn a_profile_may_not_name_a_method_and_a_method_file() {
    let error = Config::parse(
        "schema = 1\n\
         \n\
         [[profile]]\n\
         name = \"mine\"\n\
         method = \"vni\"\n\
         method_file = \"methods/mine.toml\"\n",
    )
    .expect_err("the file is refused");
    assert!(
        error.message.contains("not both"),
        "message was {:?}",
        error.message
    );
}
