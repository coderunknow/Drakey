//! The settings that the Drakey settings window edits, and the rules for
//! saving them to the configuration file.
//!
//! The window owns four settings: the method, the tone placement, the inline
//! policy and the Unicode form. Every other line of the file (the application
//! rules, the profiles, the method files and the comments) is kept as it was.
//! A file is written only when its new text still loads with the chosen
//! settings, so a save can never leave a file that Drakey refuses.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use drakey_config::Config;
use drakey_core::{Action, Engine, Method, Options, ToneStyle, UnicodeForm};
use drakey_session::InlineEdit;

/// Largest settings document accepted by the settings application.
pub const MAX_SETTINGS_FILE_BYTES: u64 = 1024 * 1024;

/// Maximum UTF-8 input size rendered by the live settings preview each frame.
pub const MAX_TRIAL_BYTES: usize = 64 * 1024;

/// Read a settings file without allowing an unexpectedly large file to exhaust memory.
///
/// # Errors
///
/// Returns an I/O error if the file cannot be read, is not UTF-8, or exceeds the limit.
pub fn read_settings_file(path: &Path) -> std::io::Result<String> {
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(MAX_SETTINGS_FILE_BYTES + 1)
        .read_to_string(&mut text)?;
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > MAX_SETTINGS_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("settings file exceeds {MAX_SETTINGS_FILE_BYTES} bytes"),
        ));
    }
    Ok(text)
}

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

/// Render the settings preview only when its UTF-8 input is within the per-frame work bound.
#[must_use]
pub fn preview_text(settings: &Settings, keys: &str) -> Option<String> {
    if keys.len() > MAX_TRIAL_BYTES {
        return None;
    }
    Some(type_text(settings, keys))
}

/// Types keys as the playground does, one word per line.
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

/// Writes `text` to `path` through a uniquely created temporary file in the same
/// directory, so a failed write leaves the previous file in place. On Unix the
/// temporary (and therefore the replacement) is user-readable/writable only.
///
/// # Errors
///
/// Returns the error of the write or of the rename.
pub fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let (temporary, mut file) = create_temporary_file(path, &NEXT_TEMP)?;
    let write_result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

/// Allocates a same-directory temporary without ever opening the destination
/// itself, even when the user chose a name matching a temporary candidate.
fn create_temporary_file(
    path: &Path,
    sequence_counter: &AtomicU64,
) -> std::io::Result<(std::path::PathBuf, std::fs::File)> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for _ in 0..32 {
        let sequence = sequence_counter.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".drakey-{}-{sequence}.tmp", std::process::id()));
        // Compare ASCII case-insensitively: Windows and some macOS volumes
        // treat differently cased names as the same path. Opening such a
        // candidate could expose a partial settings document as the destination.
        if candidate
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .zip(path.file_name().and_then(std::ffi::OsStr::to_str))
            .is_some_and(|(candidate, destination)| candidate.eq_ignore_ascii_case(destination))
        {
            continue;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&candidate) {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate a unique temporary settings file",
    ))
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
    use std::io::Write;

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
    fn preview_pauses_for_oversized_paste_without_changing_the_input() {
        let input = "a".repeat(super::MAX_TRIAL_BYTES + 1);
        assert_eq!(super::preview_text(&Settings::default(), &input), None);
        assert_eq!(input.len(), super::MAX_TRIAL_BYTES + 1);
        assert_eq!(
            super::preview_text(&Settings::default(), "vieejt"),
            Some("việt".to_string())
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
    fn settings_file_reader_enforces_the_size_limit() {
        let dir = std::env::temp_dir().join(format!("drakey-settings-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("drakey.toml");
        let limit = super::MAX_SETTINGS_FILE_BYTES as usize;
        std::fs::write(&path, "#".repeat(limit)).expect("write exactly-sized config");
        let accepted = super::read_settings_file(&path);
        std::fs::write(&path, "#".repeat(limit + 1)).expect("write oversized config");
        let refused = super::read_settings_file(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(matches!(accepted, Ok(text) if text.len() == limit));
        let error = refused.expect_err("oversized settings file is refused");
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    }

    #[cfg(unix)]
    #[test]
    fn a_precreated_legacy_temp_symlink_is_never_followed() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("drakey-settings-link-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("drakey.toml");
        let sentinel = dir.join("sentinel");
        let legacy_temp = dir.join("drakey.toml.tmp");
        std::fs::write(&sentinel, "keep me").expect("sentinel");
        symlink(&sentinel, &legacy_temp).expect("legacy temporary symlink");
        write_atomically(&path, "schema = 1\n").expect("save");
        let sentinel_text = std::fs::read_to_string(&sentinel).expect("sentinel contents");
        let saved = std::fs::read_to_string(&path).expect("saved config");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(sentinel_text, "keep me");
        assert_eq!(saved, "schema = 1\n");
    }

    #[test]
    fn a_case_insensitive_temporary_candidate_never_creates_the_destination_early() {
        use std::sync::atomic::AtomicU64;

        let dir =
            std::env::temp_dir().join(format!("drakey-settings-collision-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let destination_name = format!(".DRAKEY-{}-0.TMP", std::process::id());
        let path = dir.join(destination_name);
        let sequence = AtomicU64::new(0);

        let (temporary, mut file) = super::create_temporary_file(&path, &sequence)
            .expect("allocator skips the destination collision");
        file.write_all(b"complete settings")
            .expect("write temporary");
        assert_eq!(sequence.load(std::sync::atomic::Ordering::Relaxed), 2);
        assert!(
            !path.exists(),
            "destination must not be exposed before rename"
        );
        assert_ne!(temporary, path);
        drop(file);
        std::fs::remove_file(&temporary).expect("remove temporary");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn long_configuration_names_still_save_with_a_short_temporary_name() {
        let dir = std::env::temp_dir().join(format!("drakey-settings-long-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join(format!("{}.toml", "a".repeat(245)));
        write_atomically(&path, "schema = 1\n").expect("save long filename");
        assert_eq!(
            std::fs::read_to_string(&path).expect("saved config"),
            "schema = 1\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn concurrent_writes_leave_one_complete_settings_file() {
        let dir = std::env::temp_dir().join(format!("drakey-settings-race-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("drakey.toml");
        let writers = (0..8)
            .map(|writer| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let text = format!("schema = 1\n# writer = {writer}\n");
                    write_atomically(&path, &text).expect("concurrent save");
                    text
                })
            })
            .collect::<Vec<_>>();
        let expected = writers
            .into_iter()
            .map(|writer| writer.join().expect("writer thread"))
            .collect::<Vec<_>>();
        let saved = std::fs::read_to_string(&path).expect("saved config");
        let files = std::fs::read_dir(&dir)
            .expect("directory contents")
            .filter_map(Result::ok)
            .count();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            expected.contains(&saved),
            "saved file must be one complete write"
        );
        assert!(
            Config::parse(&saved).is_ok(),
            "saved TOML must parse: {saved:?}"
        );
        assert_eq!(files, 1, "concurrent temporary files were left behind");
    }

    #[test]
    fn writing_replaces_the_file_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("drakey-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let path = dir.join("drakey.toml");
        write_atomically(&path, "schema = 1\n").expect("first write");
        write_atomically(&path, "schema = 1\nmethod = \"vni\"\n").expect("second write");
        let read = std::fs::read_to_string(&path).expect("read");
        let files = std::fs::read_dir(&dir)
            .expect("directory contents")
            .filter_map(Result::ok)
            .count();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "settings must be private to the user");
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(read, "schema = 1\nmethod = \"vni\"\n");
        assert_eq!(files, 1, "temporary file was left behind");
    }
}
