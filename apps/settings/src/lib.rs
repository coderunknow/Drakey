//! The settings that the Drakey settings window edits, and the rules for
//! saving them to the configuration file.
//!
//! The window owns four settings: the method, the tone placement, the inline
//! policy and the Unicode form. Every other line of the file (the application
//! rules, the profiles, the method files and the comments) is kept as it was.
//! A file is written only when its new text still loads with the chosen
//! settings, so a save can never leave a file that Drakey refuses.

use std::path::Path;

use drakey_config::Config;
use drakey_core::{Action, Engine, Method, Options, ToneStyle, UnicodeForm};
use drakey_session::InlineEdit;

/// The settings the window edits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    /// The input method.
    pub method: Method,
    /// Where the tone mark is written.
    pub tone_style: ToneStyle,
    /// When the session may edit the text inline.
    pub inline_edit: InlineEdit,
    /// The Unicode form of the composed text.
    pub unicode: UnicodeForm,
}

impl Settings {
    /// The settings of a loaded configuration.
    #[must_use]
    pub fn from_config(config: &Config) -> Settings {
        Settings {
            method: config.method,
            tone_style: config.tone_style,
            inline_edit: config.inline_edit,
            unicode: config.unicode,
        }
    }

    /// The engine options these settings give.
    #[must_use]
    pub fn options(&self) -> Options {
        Options {
            method: self.method,
            tone_style: self.tone_style,
            unicode: self.unicode,
            ..Options::default()
        }
    }
}

/// The new text of the configuration file: `original` with the four settings
/// replaced, every other line kept, and the result checked by loading it.
///
/// # Errors
///
/// Returns the reason when nothing should be written: the file names a method
/// by id (the window would overwrite that id), the file does not load, or the
/// new text does not load with the chosen settings.
pub fn apply(original: &str, settings: &Settings) -> Result<String, String> {
    if !original.trim().is_empty() {
        let current = Config::parse(original).map_err(|error| format!("{error}"))?;
        if current.method_id.is_some() {
            return Err("this file names its method by id; change that line by hand".to_string());
        }
    }
    let owned = [
        ("method", method_name(settings.method)),
        ("tone_style", tone_name(settings.tone_style)),
        ("inline_edit", inline_name(settings.inline_edit)),
        ("unicode", unicode_name(settings.unicode)),
    ];
    let mut lines: Vec<String> = original.lines().map(str::to_string).collect();
    let table = first_table(&lines);
    if !lines
        .iter()
        .take(table)
        .any(|line| is_assignment(line, "schema"))
    {
        lines.insert(0, "schema = 1".to_string());
    }
    for (key, value) in owned {
        let text = format!("{key} = \"{value}\"");
        let table = first_table(&lines);
        match lines
            .iter()
            .take(table)
            .position(|line| is_assignment(line, key))
        {
            Some(index) => {
                if let Some(line) = lines.get_mut(index) {
                    let updated = with_comment(line.as_str(), &text);
                    *line = updated;
                }
            }
            None => {
                let at = lines
                    .iter()
                    .take(table)
                    .position(|line| is_assignment(line, "schema"))
                    .map_or(0, |index| index + 1);
                lines.insert(at, text);
            }
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    let loaded =
        Config::parse(&text).map_err(|error| format!("the file would not load: {error}"))?;
    if Settings::from_config(&loaded) != *settings {
        return Err("the new file does not hold the chosen settings".to_string());
    }
    Ok(text)
}

/// Types `keys` with the settings, one word per line, as the playground does.
#[must_use]
pub fn type_text(settings: &Settings, keys: &str) -> String {
    let mut engine = Engine::new(settings.options());
    keys.lines()
        .map(|line| {
            engine.reset();
            type_line(&mut engine, line)
        })
        .collect::<Vec<String>>()
        .join("\n")
}

fn type_line(engine: &mut Engine, keys: &str) -> String {
    let mut buffer = String::new();
    for ch in keys.chars() {
        match engine.key(ch) {
            Action::PassThrough => buffer.push(ch),
            Action::Replace { before, text } => {
                for _ in 0..before {
                    buffer.pop();
                }
                buffer.push_str(&text);
            }
        }
    }
    buffer
}

/// Writes `text` to `path` through a temporary file in the same directory, so
/// that a failed write leaves the previous file in place.
///
/// # Errors
///
/// Returns the error of the write or of the rename.
pub fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = Path::new(&temporary);
    std::fs::write(temporary, text)?;
    std::fs::rename(temporary, path)
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Telex => "telex",
        Method::SimpleTelex => "simple-telex",
        Method::Vni => "vni",
        Method::Viqr => "viqr",
    }
}

fn tone_name(style: ToneStyle) -> &'static str {
    match style {
        ToneStyle::Old => "old",
        ToneStyle::New => "new",
    }
}

fn inline_name(edit: InlineEdit) -> &'static str {
    match edit {
        InlineEdit::Auto => "auto",
        InlineEdit::Always => "always",
        InlineEdit::Never => "never",
    }
}

fn unicode_name(form: UnicodeForm) -> &'static str {
    match form {
        UnicodeForm::Nfc => "nfc",
        UnicodeForm::Nfd => "nfd",
    }
}

/// `text`, with the comment that `old` ends with, so a replaced setting keeps
/// its note. The values the window writes never contain `#`.
fn with_comment(old: &str, text: &str) -> String {
    match old.find('#') {
        Some(at) => format!("{text} {}", old.get(at..).unwrap_or_default()),
        None => text.to_string(),
    }
}

/// Whether `line` assigns `key` (`key = ...`), and not a longer key that
/// starts with it.
fn is_assignment(line: &str, key: &str) -> bool {
    line.trim_start()
        .strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

/// The index of the first table header, or the number of lines when there is none.
fn first_table(lines: &[String]) -> usize {
    lines
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .unwrap_or(lines.len())
}

#[cfg(test)]
mod tests {
    use super::{apply, type_text, write_atomically, Settings};
    use drakey_config::Config;
    use drakey_core::{Method, ToneStyle, UnicodeForm};
    use drakey_session::InlineEdit;

    const FILE: &str = "# Drakey settings.\nschema = 1\nmethod = \"telex\"\n\n\
# Where the tone goes.\ntone_style = \"old\"\n\n\
[[app]]\nname = \"Editor\"\nreason = \"rewrites the text\"\n\n\
[[profile]]\nname = \"vni\"\nmethod = \"vni\"\n";

    fn vni_settings() -> Settings {
        Settings {
            method: Method::Vni,
            tone_style: ToneStyle::New,
            inline_edit: InlineEdit::Never,
            unicode: UnicodeForm::Nfd,
        }
    }

    #[test]
    fn the_chosen_settings_are_written_and_load_back() {
        let text = apply(FILE, &vni_settings()).expect("applies");
        let config = Config::parse(&text).expect("loads");
        assert_eq!(Settings::from_config(&config), vni_settings());
    }

    #[test]
    fn every_other_line_is_kept_as_it_was() {
        let text = apply(FILE, &vni_settings()).expect("applies");
        for line in [
            "# Drakey settings.",
            "# Where the tone goes.",
            "[[app]]",
            "name = \"Editor\"",
            "reason = \"rewrites the text\"",
            "[[profile]]",
            "name = \"vni\"",
        ] {
            assert!(text.lines().any(|kept| kept == line), "{line}");
        }
    }

    #[test]
    fn a_replaced_setting_keeps_its_comment() {
        let file = "schema = 1\nmethod = \"telex\" # the everyday method\n";
        let text = apply(file, &vni_settings()).expect("applies");
        let wanted = "method = \"vni\" # the everyday method";
        assert!(text.lines().any(|line| line == wanted), "{text}");
    }

    #[test]
    fn a_file_without_a_schema_gets_one() {
        let text = apply("", &Settings::default()).expect("applies");
        assert!(text.starts_with("schema = 1\n"), "{text}");
        assert!(Config::parse(&text).is_ok());
    }

    #[test]
    fn a_file_that_would_not_load_is_not_written() {
        let broken = "schema = 1\n[[app]\nname = \"x\"\n";
        assert!(apply(broken, &Settings::default()).is_err());
        let newer = "schema = 2\n";
        assert!(apply(newer, &Settings::default()).is_err());
    }

    #[test]
    fn a_file_that_names_its_method_by_id_is_left_for_hand_editing() {
        let by_id = "schema = 1\nmethod = \"my-method\"\n";
        let refused = apply(by_id, &Settings::default());
        assert!(refused.is_err(), "{refused:?}");
    }

    #[test]
    fn the_try_it_panel_types_one_word_per_line() {
        assert_eq!(
            type_text(&Settings::default(), "vieejt nam\naa"),
            "việt nam\nâ"
        );
    }

    #[test]
    fn decomposed_output_is_chosen_by_the_form() {
        let nfd = Settings {
            unicode: UnicodeForm::Nfd,
            ..Settings::default()
        };
        let text = type_text(&nfd, "vieejt");
        assert!(!text.contains('\u{1EC7}'), "{text}");
        assert!(text.chars().count() > 5, "{text}");
    }

    #[test]
    fn writing_replaces_the_file_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("drakey-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("drakey.toml");
        write_atomically(&path, "schema = 1\n").expect("first write");
        write_atomically(&path, "schema = 1\nmethod = \"vni\"\n").expect("second write");
        let read = std::fs::read_to_string(&path).expect("read");
        let temporary_left = dir.join("drakey.toml.tmp").exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read, "schema = 1\nmethod = \"vni\"\n");
        assert!(!temporary_left);
    }
}
