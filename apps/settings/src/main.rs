//! Dependency-free command-line settings editor.
//!
//! The audited GUI, clipboard and bundled-font dependency tree was removed.
//! This small frontend keeps the safe config-preserving edit and preview
//! routines in the local `drakey-settings` library.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use drakey_config::Config;
use drakey_core::{Method, ToneStyle, UnicodeForm};
use drakey_session::InlineEdit;
use drakey_settings::{apply, preview_text, read_settings_file, write_atomically, Settings};

const DEFAULT_FILE: &str = "drakey.toml";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let (path, command_index) = match args.first().map(String::as_str) {
        Some("--file") => {
            let path = args.get(1).ok_or("--file requires a path")?;
            (PathBuf::from(path), 2)
        }
        _ => (PathBuf::from(DEFAULT_FILE), 0),
    };
    let command = args
        .get(command_index)
        .map(String::as_str)
        .unwrap_or("help");
    let operands = args.get(command_index + 1..).unwrap_or_default();

    match command {
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "show" => show(&path),
        "check" => check(&path),
        "preview" => preview(&path, operands),
        "set" => set(&path, operands),
        other => Err(format!(
            "unknown command '{other}'. Run drakey-settings help."
        )),
    }
}

fn read_existing(path: &Path) -> Result<String, String> {
    match read_settings_file(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn load_settings(text: &str) -> Result<Settings, String> {
    if text.trim().is_empty() {
        return Ok(Settings::default());
    }
    let config = Config::parse(text).map_err(|error| error.to_string())?;
    Ok(Settings::from_config(&config))
}

fn show(path: &Path) -> Result<(), String> {
    let text = read_existing(path)?;
    let settings = load_settings(&text)?;
    println!("file: {}", path.display());
    println!("method: {}", method_name(settings.method));
    println!("tone_style: {}", tone_name(settings.tone_style));
    println!("inline_edit: {}", inline_name(settings.inline_edit));
    println!("unicode: {}", unicode_name(settings.unicode));
    Ok(())
}

fn check(path: &Path) -> Result<(), String> {
    let text = read_settings_file(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    Config::parse(&text).map_err(|error| error.to_string())?;
    println!("ok: {}", path.display());
    Ok(())
}

fn preview(path: &Path, operands: &[String]) -> Result<(), String> {
    if operands.is_empty() {
        return Err(
            "preview requires text to type; quote spaces, for example: preview 'vieejt nam'"
                .to_string(),
        );
    }
    let text = read_existing(path)?;
    let settings = load_settings(&text)?;
    let keys = operands.join(" ");
    let output = preview_text(&settings, &keys)
        .ok_or("preview input exceeds the 64 KiB work limit; shorten the input")?;
    println!("{output}");
    Ok(())
}

fn set(path: &Path, operands: &[String]) -> Result<(), String> {
    if operands.len() != 2 {
        return Err("set requires a setting name and value; run drakey-settings help".to_string());
    }
    let key = operands.first().map(String::as_str).unwrap_or_default();
    let value = operands.get(1).map(String::as_str).unwrap_or_default();
    let original = read_existing(path)?;
    let mut settings = load_settings(&original)?;

    match (key, value) {
        ("method", "telex") => settings.method = Method::Telex,
        ("method", "simple-telex") => settings.method = Method::SimpleTelex,
        ("method", "vni") => settings.method = Method::Vni,
        ("method", "viqr") => settings.method = Method::Viqr,
        ("tone_style", "old") => settings.tone_style = ToneStyle::Old,
        ("tone_style", "new") => settings.tone_style = ToneStyle::New,
        ("inline_edit", "auto") => settings.inline_edit = InlineEdit::Auto,
        ("inline_edit", "always") => settings.inline_edit = InlineEdit::Always,
        ("inline_edit", "never") => settings.inline_edit = InlineEdit::Never,
        ("unicode", "nfc") => settings.unicode = UnicodeForm::Nfc,
        ("unicode", "nfd") => settings.unicode = UnicodeForm::Nfd,
        ("method", _) => return Err("method must be telex, simple-telex, vni, or viqr".to_string()),
        ("tone_style", _) => return Err("tone_style must be old or new".to_string()),
        ("inline_edit", _) => return Err("inline_edit must be auto, always, or never".to_string()),
        ("unicode", _) => return Err("unicode must be nfc or nfd".to_string()),
        _ => {
            return Err(
                "unknown setting; choose method, tone_style, inline_edit, or unicode".to_string(),
            )
        }
    }

    // Refuse a lost update if another writer changed the file after we read it.
    let on_disk = read_existing(path)?;
    if on_disk != original {
        return Err("configuration changed while editing; retry after reloading".to_string());
    }
    let updated = apply(&original, &settings)?;
    write_atomically(path, &updated)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    println!("saved: {}", path.display());
    Ok(())
}

fn print_help() {
    println!(
        "Drakey settings (dependency-free CLI)\n\
         usage: drakey-settings [--file PATH] <command> [arguments]\n\
         commands:\n\
         \x20 show                 print the effective settings (missing file uses defaults)\n\
         \x20 check                validate an existing configuration file\n\
         \x20 set KEY VALUE        update method, tone_style, inline_edit, or unicode\n\
         \x20 preview TEXT         type quoted keys through the configured engine\n\
         \x20 help                 show this help\n\
         set values: method=telex|simple-telex|vni|viqr, tone_style=old|new,\n\
         \x20 inline_edit=auto|always|never, unicode=nfc|nfd"
    );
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
