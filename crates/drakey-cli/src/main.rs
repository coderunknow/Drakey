//! `drakey` command line: type, check, replay, benchmark and validate.
//!
//! Used by CI and by contributors as the fastest feedback loop; the engine is
//! identical to the one the OS adapters call.

mod json;
mod serve;

use std::process::ExitCode;
use std::time::Instant;

use drakey_core::{Action, Engine, Method, Options, ToneStyle, UnicodeForm};

const USAGE: &str = "\
drakey — Vietnamese input engine tools

USAGE:
  drakey type [--method M] [--method-file F] [--config F] [--profile P] [--tone-style S]
              [--macros F] [--nfd] [--json] <keys>
  drakey type [--method M] [--config F] [--profile P] [--tone-style S] [--nfd] --stdin
               (standard input capped at 64 MiB)
  drakey shell [--method M] [--tone-style S] [--nfd]   (type a line, read the text; :quit ends)
  drakey serve [--bind ADDR] [--allow-host NAME]...   (browser playground; 127.0.0.1:7878)
  drakey check <transcript.tsv|->...   (\"-\" reads standard input)
  drakey replay <transcript.jsonl> [--method M] [--tone-style S]
  drakey bench [--method M] [--iters N] [--max-p99-us US] [--json]
  drakey validate <word>
  drakey validate --stdin [--json]   (validate one word per input line; input capped at 1 MiB)
  drakey method check [--strict] <method.toml>...
  drakey config check <config.toml>...
  drakey config show <config.toml> [--profile P]
  drakey macros check <macros.toml>...
  drakey apps <policy.toml>
  drakey methods [--config F]   (with a config: also the method files of its method_dir
                                 and of its methods directory)
  drakey diagnose [--config F] [--json]  (text-free report; no typed text or full paths)
  drakey --version | --help

METHODS: telex, simple-telex, vni, viqr
STYLES:  old, new
FORMS:   nfc (default), nfd

TSV format:    keys<TAB>expected        (one word per line, `#` comment)
JSONL format:  key {\"ch\":\"v\"} or {\"code\":\"backspace\"}/{\"code\":\"escape\"}
               see docs/planning/15-test-benchmark.md §3.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    };
    let rest = args.get(1..).unwrap_or(&[]);
    match command.as_str() {
        "type" => cmd_type(rest),
        "shell" => cmd_shell(rest),
        "serve" => cmd_serve(rest),
        "check" => cmd_check(rest),
        "replay" => cmd_replay(rest),
        "bench" => cmd_bench(rest),
        "validate" => cmd_validate(rest),
        "method" => cmd_method(rest),
        "config" => cmd_config(rest),
        "macros" => cmd_macros(rest),
        "apps" => cmd_apps(rest),
        "methods" => cmd_methods(rest),
        "diagnose" => cmd_diagnose(rest),
        "-V" | "--version" | "version" => {
            println!("drakey {}", drakey_core::version());
            ExitCode::SUCCESS
        }
        "-h" | "--help" | "help" => {
            println!("drakey {}\n\n{USAGE}", drakey_core::version());
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn parse_options(args: &[String]) -> Result<(Options, Vec<String>), String> {
    parse_options_with(args, Options::default())
}

fn option_value<'a>(
    args: &'a [String],
    index: usize,
    arg: &'a str,
    name: &str,
) -> Result<&'a str, String> {
    if let Some(value) = arg
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('='))
    {
        return Ok(value);
    }
    if arg == name {
        return args
            .get(index + 1)
            .map(String::as_str)
            .ok_or_else(|| format!("{name} needs a value"));
    }
    Err(format!("{name} needs a value"))
}

/// Parses the options, starting from `base`.
///
/// A configuration file provides the base, so a flag on the command line
/// always wins over the file.
fn parse_options_with(args: &[String], base: Options) -> Result<(Options, Vec<String>), String> {
    let mut options = base;
    let mut positional = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if arg == "--method" || arg.starts_with("--method=") {
            let name = option_value(args, index, arg, "--method")?;
            options.method = Method::parse(name).ok_or_else(|| {
                format!("unknown method {name:?}; expected telex, simple-telex, vni or viqr")
            })?;
            index += if arg == "--method" { 2 } else { 1 };
        } else if arg == "--tone-style" || arg.starts_with("--tone-style=") {
            let name = option_value(args, index, arg, "--tone-style")?;
            options.tone_style = ToneStyle::parse(name)
                .ok_or_else(|| format!("unknown tone style {name:?}; expected old or new"))?;
            index += if arg == "--tone-style" { 2 } else { 1 };
        } else if arg == "--unicode" || arg.starts_with("--unicode=") {
            let name = option_value(args, index, arg, "--unicode")?;
            options.unicode = UnicodeForm::parse(name)
                .ok_or_else(|| format!("unknown Unicode form {name:?}; expected nfc or nfd"))?;
            index += if arg == "--unicode" { 2 } else { 1 };
        } else if arg == "--nfd" {
            options.unicode = UnicodeForm::Nfd;
            index += 1;
        } else {
            positional.push(arg.to_string());
            index += 1;
        }
    }
    Ok((options, positional))
}

fn apply_action(buffer: &mut String, action: &Action) {
    match action {
        Action::PassThrough => {}
        Action::Replace { before, text } => {
            let keep = buffer.chars().count().saturating_sub(*before);
            let kept: String = buffer.chars().take(keep).collect();
            *buffer = kept;
            buffer.push_str(text);
        }
    }
}

fn type_into(engine: &mut Engine, keys: &str) -> String {
    let mut buffer = String::new();
    for ch in keys.chars() {
        let action = engine.key(ch);
        match &action {
            Action::PassThrough => buffer.push(ch),
            Action::Replace { .. } => apply_action(&mut buffer, &action),
        }
    }
    buffer
}

/// Types every line of `input` as its own word and returns one result per line.
///
/// The engine is reset before each line: a line never continues the word of
/// the line before it, even when that word ended in an open modifier such as
/// the first `a` of `aa`.
fn type_lines(engine: &mut Engine, input: &str) -> Vec<String> {
    input
        .lines()
        .map(|line| {
            engine.reset();
            type_into(engine, line)
        })
        .collect()
}

fn cmd_type(args: &[String]) -> ExitCode {
    let wants_json = args.iter().any(|arg| arg == "--json");
    let wants_stdin = args.iter().any(|arg| arg == "--stdin");
    let mut method_file: Option<std::path::PathBuf> = None;
    let mut config_file: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut macros_file: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if let Some(value) = arg.strip_prefix("--macros=") {
            macros_file = Some(value.to_string());
            index += 1;
        } else if arg == "--macros" {
            if let Some(value) = args.get(index + 1) {
                macros_file = Some(value.clone());
            }
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--method-file=") {
            method_file = Some(std::path::PathBuf::from(value));
            index += 1;
        } else if arg == "--method-file" {
            if let Some(value) = args.get(index + 1) {
                method_file = Some(std::path::PathBuf::from(value));
            }
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--config=") {
            config_file = Some(value.to_string());
            index += 1;
        } else if arg == "--config" {
            if let Some(value) = args.get(index + 1) {
                config_file = Some(value.clone());
            }
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--profile=") {
            profile = Some(value.to_string());
            index += 1;
        } else if arg == "--profile" {
            if let Some(value) = args.get(index + 1) {
                profile = Some(value.clone());
            }
            index += 2;
        } else if arg == "--json" || arg == "--stdin" {
            index += 1;
        } else {
            filtered.push(arg.to_string());
            index += 1;
        }
    }
    if profile.is_some() && config_file.is_none() {
        eprintln!("error: --profile needs a configuration file (--config)");
        return ExitCode::FAILURE;
    }
    let mut base = Options::default();
    if let Some(path) = config_file.as_deref() {
        match load_config(path) {
            Ok(config) => {
                // A profile is a named set of settings of the file; the
                // flags on the command line still win over both.
                let config = match profile.as_deref() {
                    Some(name) => match config.with_profile(name) {
                        Ok(config) => config,
                        Err(error) => {
                            eprintln!("error: {path}: {error}");
                            return ExitCode::FAILURE;
                        }
                    },
                    None => config,
                };
                base = config.options();
                // The file may name the method file; the path is relative to
                // the directory of the configuration file. A --method on the
                // command line names the method itself, so the file of the
                // configuration must not replace it.
                let method_on_command_line = filtered
                    .iter()
                    .any(|arg| arg == "--method" || arg.starts_with("--method="));
                if method_file.is_none() && !method_on_command_line {
                    match (config.method_file.as_deref(), config.method_id.as_deref()) {
                        (Some(_), Some(_)) => {
                            eprintln!("error: {path}: use a method id or a method_file, not both");
                            return ExitCode::FAILURE;
                        }
                        (Some(named), None) => {
                            method_file = Some(resolve_against(path, named));
                        }
                        (None, Some(id)) => match method_file_for_id(path, &config, id) {
                            Ok(found) => method_file = Some(found),
                            Err(message) => {
                                eprintln!("error: {path}: {message}");
                                return ExitCode::FAILURE;
                            }
                        },
                        (None, None) => {}
                    }
                }
            }
            Err(message) => {
                eprintln!("error: {message}");
                return ExitCode::FAILURE;
            }
        }
    }
    let (options, positional) = match parse_options_with(&filtered, base) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let keys = positional.join(" ");
    let mut engine = match load_method(method_file.as_deref(), options) {
        Ok(engine) => engine,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(path) = macros_file.as_deref() {
        match load_macros(path) {
            Ok(macros) => engine.set_macros(macros),
            Err(message) => {
                eprintln!("error: {message}");
                return ExitCode::FAILURE;
            }
        }
    }
    if wants_stdin {
        if wants_json || !positional.is_empty() {
            eprintln!("error: --stdin takes its keys from input, not from arguments");
            return ExitCode::FAILURE;
        }
        let input = match read_stdin_bounded(std::io::stdin(), MAX_TRANSCRIPT_BYTES) {
            Ok(input) => input,
            Err(error) => {
                eprintln!("error: cannot read standard input: {error}");
                return ExitCode::FAILURE;
            }
        };
        for line in type_lines(&mut engine, &input) {
            println!("{line}");
        }
        return ExitCode::SUCCESS;
    }
    if wants_json {
        // NDJSON: one line per key, for adapter debugging and diffing.
        for ch in keys.chars() {
            let action = engine.key(ch);
            let (kind, before, text) = match &action {
                Action::PassThrough => ("pass", 0, String::new()),
                Action::Replace { before, text } => ("replace", *before, text.clone()),
            };
            println!(
                "{{\"key\":\"{}\",\"action\":\"{kind}\",\"before\":{before},\"text\":\"{}\",\"word\":\"{}\",\"raw_keys\":\"{}\",\"pending\":{}}}",
                json::escape(&ch.to_string()),
                json::escape(&text),
                json::escape(&engine.text()),
                json::escape(&engine.raw_keys()),
                engine.is_composing(),
            );
        }
        return ExitCode::SUCCESS;
    }
    println!("{}", type_into(&mut engine, &keys));
    ExitCode::SUCCESS
}

/// The help that `drakey shell` prints on `:help`.
const SHELL_HELP: &str = "Type keys as in `drakey type`. Each line is one piece of text: the \
result is printed under it, and the next line starts fresh. :help shows this, :quit (or \
the end of input) ends.";

/// Runs the interactive shell: one line of keys in, one line of text out.
///
/// The prompt goes to `prompt` (standard error in the program), so `out` holds
/// only the results and can be copied as they are.
fn run_shell(
    engine: &mut Engine,
    mut input: impl std::io::BufRead,
    out: &mut impl std::io::Write,
    prompt: &mut impl std::io::Write,
) -> std::io::Result<()> {
    let mut line = String::new();
    loop {
        write!(prompt, "drakey> ")?;
        prompt.flush()?;
        line.clear();
        if input.read_line(&mut line)? == 0 {
            writeln!(prompt)?;
            return Ok(());
        }
        match line.trim_end_matches(['\r', '\n']) {
            ":quit" => return Ok(()),
            ":help" => writeln!(out, "{SHELL_HELP}")?,
            keys => {
                engine.reset();
                writeln!(out, "{}", type_into(engine, keys))?;
            }
        }
    }
}

fn cmd_shell(args: &[String]) -> ExitCode {
    let (options, positional) = match parse_options(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if !positional.is_empty() {
        eprintln!("usage: drakey shell [--method M] [--tone-style S] [--nfd]");
        return ExitCode::FAILURE;
    }
    let mut engine = Engine::new(options);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    let mut prompt = std::io::stderr().lock();
    match run_shell(&mut engine, stdin.lock(), &mut out, &mut prompt) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

/// The host names the playground accepts by default: the loopback names.
const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

/// Runs the browser playground. It listens on the loopback address unless
/// `--bind` says otherwise, and then it accepts only the host names it knows:
/// the loopback names, plus each `--allow-host`.
fn cmd_serve(args: &[String]) -> ExitCode {
    const USAGE: &str = "usage: drakey serve [--bind ADDR] [--allow-host NAME]...";
    let mut bind = String::from("127.0.0.1:7878");
    let mut allowed: Vec<String> = LOOPBACK_HOSTS.iter().map(|name| name.to_string()).collect();
    let mut index = 0;
    while let Some(arg) = args.get(index) {
        match (arg.as_str(), args.get(index + 1)) {
            ("--bind", Some(value)) => bind = value.clone(),
            ("--allow-host", Some(value)) => allowed.push(value.clone()),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::FAILURE;
            }
        }
        index += 2;
    }
    let listener = match std::net::TcpListener::bind(&bind) {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("error: cannot listen on {bind}: {err}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!("drakey playground: http://{bind}/ (Ctrl-C stops it; typed text is not logged)");
    match serve::serve(&listener, &allowed) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_check(args: &[String]) -> ExitCode {
    let (options, positional) = match parse_options(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if positional.is_empty() {
        eprintln!("usage: drakey check <transcript.tsv|->...");
        return ExitCode::FAILURE;
    }
    let mut total_checked = 0usize;
    let mut total_failures = 0usize;
    for path in &positional {
        // A transcript from another tool can be piped in with `-`.
        let read = if path == "-" {
            read_stdin_bounded(std::io::stdin(), MAX_TRANSCRIPT_BYTES)
        } else {
            read_bounded_with_limit(std::path::Path::new(path), MAX_TRANSCRIPT_BYTES)
        };
        let data = match read {
            Ok(data) => data,
            Err(err) => {
                eprintln!("error: cannot read {path}: {err}");
                total_failures += 1;
                continue;
            }
        };
        for (line_no, raw) in data.lines().enumerate() {
            let line = raw.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let keys = fields.next().unwrap_or_default();
            let Some(expected) = fields.next() else {
                eprintln!("{path}:{}: missing expected column", line_no + 1);
                total_failures += 1;
                continue;
            };
            let mut engine = Engine::new(options);
            let actual = type_into(&mut engine, keys);
            total_checked += 1;
            if actual != expected {
                eprintln!(
                    "{path}:{}: {keys:?} => {actual:?}, expected {expected:?}",
                    line_no + 1
                );
                total_failures += 1;
            }
        }
    }
    if total_failures == 0 {
        println!("ok: {total_checked} transcripts");
        ExitCode::SUCCESS
    } else {
        eprintln!("{total_failures} of {total_checked} transcripts failed");
        ExitCode::FAILURE
    }
}

/// One observed effect, normalised for comparison: `(kind, deleted, text)`.
type Effect = (String, usize, String);

fn describe(action: &Action) -> Vec<Effect> {
    match action {
        Action::PassThrough => vec![("pass".to_string(), 0, String::new())],
        Action::Replace { before, text } if *before == 0 => {
            vec![("insert".to_string(), 0, text.clone())]
        }
        Action::Replace { before, text } => {
            vec![("replace".to_string(), *before, text.clone())]
        }
    }
}

fn expected_effects(value: &json::Json) -> Result<Option<Vec<Effect>>, String> {
    let Some(value) = value.get("effects") else {
        return Ok(None);
    };
    let items = value
        .as_array()
        .ok_or_else(|| "expect.effects must be an array".to_string())?;
    let mut effects = Vec::with_capacity(items.len());
    for item in items {
        let kind = item
            .get("t")
            .and_then(json::Json::as_str)
            .ok_or_else(|| "each expected effect needs a string 't'".to_string())?;
        if !matches!(kind, "pass" | "insert" | "replace") {
            return Err(format!("unknown expected effect kind {kind:?}"));
        }
        let deleted = match item.get("del") {
            Some(value) => value
                .as_u64()
                .and_then(|count| usize::try_from(count).ok())
                .ok_or_else(|| "effect del must be a non-negative integer".to_string())?,
            None if kind == "replace" => {
                return Err("a replace effect needs an integer 'del'".to_string());
            }
            None => 0,
        };
        let text = match item.get("text") {
            Some(value) => value
                .as_str()
                .ok_or_else(|| "effect text must be a string".to_string())?
                .to_string(),
            None => String::new(),
        };
        effects.push((kind.to_string(), deleted, text));
    }
    Ok(Some(effects))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReplayInput {
    Character(char),
    Backspace,
    Escape,
}

/// A replay key is either one Unicode scalar or a supported editing key.
fn replay_input(document: &json::Json) -> Result<ReplayInput, String> {
    let key = document
        .get("key")
        .ok_or_else(|| "missing key object".to_string())?;
    let character = key.get("ch");
    let code = key.get("code");
    match (character, code) {
        (Some(value), None) => {
            let text = value
                .as_str()
                .ok_or_else(|| "key.ch must be a string".to_string())?;
            let mut characters = text.chars();
            let Some(character) = characters.next().filter(|_| characters.next().is_none()) else {
                return Err("key.ch must contain exactly one Unicode scalar".to_string());
            };
            Ok(ReplayInput::Character(character))
        }
        (None, Some(value)) => match value.as_str() {
            Some("backspace") => Ok(ReplayInput::Backspace),
            Some("escape") => Ok(ReplayInput::Escape),
            Some(other) => Err(format!("unknown key.code {other:?}")),
            None => Err("key.code must be a string".to_string()),
        },
        (Some(_), Some(_)) => Err("key must contain either ch or code, not both".to_string()),
        (None, None) => Err("key needs a string ch or supported code".to_string()),
    }
}

fn cmd_replay(args: &[String]) -> ExitCode {
    let (options, positional) = match parse_options(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let Some(path) = positional.first() else {
        eprintln!("usage: drakey replay <transcript.jsonl>");
        return ExitCode::FAILURE;
    };
    let data = match read_bounded_with_limit(std::path::Path::new(path), MAX_TRANSCRIPT_BYTES) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("error: cannot read {path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut engine = Engine::new(options);
    let mut checked = 0usize;
    let mut failures = 0usize;
    for (line_no, raw) in data.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let position = line_no + 1;
        let document = match json::parse(line) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("{path}:{position}: invalid JSON: {err}");
                failures += 1;
                continue;
            }
        };
        let input = match replay_input(&document) {
            Ok(input) => input,
            Err(error) => {
                eprintln!("{path}:{position}: {error}");
                failures += 1;
                continue;
            }
        };
        let Some(expect) = document.get("expect") else {
            eprintln!("{path}:{position}: missing expect object");
            failures += 1;
            continue;
        };
        if !matches!(expect, json::Json::Object(_)) {
            eprintln!("{path}:{position}: expect must be an object");
            failures += 1;
            continue;
        }
        let consumed_expected = match expect.get("consumed") {
            Some(value) => match value.as_bool() {
                Some(value) => Some(value),
                None => {
                    eprintln!("{path}:{position}: expect.consumed must be a boolean");
                    failures += 1;
                    continue;
                }
            },
            None => None,
        };
        let expected_text = match expect.get("text") {
            Some(value) => match value.as_str() {
                Some(value) => Some(value),
                None => {
                    eprintln!("{path}:{position}: expect.text must be a string");
                    failures += 1;
                    continue;
                }
            },
            None => None,
        };
        let expected_effects = match expected_effects(expect) {
            Ok(effects) => effects,
            Err(error) => {
                eprintln!("{path}:{position}: invalid effects: {error}");
                failures += 1;
                continue;
            }
        };
        let action = match input {
            ReplayInput::Character(ch) => engine.key(ch),
            ReplayInput::Backspace => engine.backspace(),
            ReplayInput::Escape => engine.escape(),
        };
        let actual = describe(&action);
        checked += 1;
        if let Some(consumed) = consumed_expected {
            let actual_consumed = actual
                .first()
                .map(|(kind, _, _)| kind != "pass")
                .unwrap_or(false);
            if consumed != actual_consumed {
                eprintln!("{path}:{position}: consumed={actual_consumed}, expected {consumed}");
                failures += 1;
                continue;
            }
        }
        if let Some(expected_text) = expected_text {
            let current = engine.text();
            if current != expected_text {
                eprintln!("{path}:{position}: text {current:?}, expected {expected_text:?}");
                failures += 1;
                continue;
            }
        }
        if let Some(expected) = expected_effects {
            if expected != actual {
                eprintln!(
                    "{path}:{position}: key {input:?} effects {actual:?}, expected {expected:?}"
                );
                failures += 1;
            }
        }
    }
    if failures == 0 {
        println!("ok: {checked} keys replayed");
        ExitCode::SUCCESS
    } else {
        eprintln!("{failures} of {checked} keys failed");
        ExitCode::FAILURE
    }
}

/// Machine-readable benchmark summary: one line, stable field names.
fn bench_json(method: &str, keys: usize, total_ms: f64, pct: [f64; 4], checksum: usize) -> String {
    let [p50, p90, p99, max] = pct;
    format!(
        "{{\"method\":\"{}\",\"keys\":{keys},\"total_ms\":{total_ms:.3},\"p50_us\":{p50:.3},\"p90_us\":{p90:.3},\"p99_us\":{p99:.3},\"max_us\":{max:.3},\"checksum\":{checksum}}}",
        json::escape(method)
    )
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() as f64 - 1.0) * fraction).round() as usize;
    sorted.get(index).copied().unwrap_or(0.0)
}

fn cmd_bench(args: &[String]) -> ExitCode {
    // `--max-p99-us` is a regression gate: fail if the p99 exceeds it.
    const DEFAULT_ITERS: usize = 20_000;
    const MAX_ITERS: usize = 100_000;
    let mut limit: Option<f64> = None;
    let mut iters: Option<usize> = None;
    let mut as_json = false;
    let mut filtered: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if arg == "--max-p99-us" {
            let Some(value) = args
                .get(index + 1)
                .and_then(|value| value.parse::<f64>().ok())
            else {
                eprintln!("error: --max-p99-us needs a finite non-negative number");
                return ExitCode::FAILURE;
            };
            if !value.is_finite() || value < 0.0 {
                eprintln!("error: --max-p99-us needs a finite non-negative number");
                return ExitCode::FAILURE;
            }
            limit = Some(value);
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--max-p99-us=") {
            let Ok(value) = value.parse::<f64>() else {
                eprintln!("error: invalid --max-p99-us value {value:?}");
                return ExitCode::FAILURE;
            };
            if !value.is_finite() || value < 0.0 {
                eprintln!("error: --max-p99-us needs a finite non-negative number");
                return ExitCode::FAILURE;
            }
            limit = Some(value);
            index += 1;
        } else if arg == "--iters" {
            let Some(value) = args
                .get(index + 1)
                .and_then(|value| value.parse::<usize>().ok())
            else {
                eprintln!("error: --iters needs an integer from 1 to {MAX_ITERS}");
                return ExitCode::FAILURE;
            };
            if !(1..=MAX_ITERS).contains(&value) || iters.replace(value).is_some() {
                eprintln!("error: --iters must be specified once, from 1 to {MAX_ITERS}");
                return ExitCode::FAILURE;
            }
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--iters=") {
            let Ok(value) = value.parse::<usize>() else {
                eprintln!("error: invalid --iters value {value:?}");
                return ExitCode::FAILURE;
            };
            if !(1..=MAX_ITERS).contains(&value) || iters.replace(value).is_some() {
                eprintln!("error: --iters must be specified once, from 1 to {MAX_ITERS}");
                return ExitCode::FAILURE;
            }
            index += 1;
        } else if arg == "--json" {
            as_json = true;
            index += 1;
        } else {
            filtered.push(arg.to_string());
            index += 1;
        }
    }
    let (options, positional) = match parse_options(&filtered) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let iters = match (iters, positional.as_slice()) {
        (Some(value), []) => value,
        (None, []) => DEFAULT_ITERS,
        (None, [legacy]) => match legacy.parse::<usize>() {
            Ok(value) if (1..=MAX_ITERS).contains(&value) => value,
            _ => {
                eprintln!("error: iterations must be from 1 to {MAX_ITERS}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("error: unexpected benchmark arguments");
            return ExitCode::FAILURE;
        }
    };
    let corpus = "vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf";
    let mut samples: Vec<f64> = Vec::with_capacity(iters.saturating_mul(corpus.len()));
    let start = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..iters {
        let mut engine = Engine::new(options);
        for ch in corpus.chars() {
            let key_start = Instant::now();
            let action = engine.key(ch);
            samples.push(key_start.elapsed().as_secs_f64());
            if let Action::Replace { text, .. } = action {
                checksum = checksum.wrapping_add(text.len());
            }
        }
    }
    let elapsed = start.elapsed();
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let keys = samples.len().max(1);
    let p50 = percentile(&samples, 0.50) * 1e6;
    let p90 = percentile(&samples, 0.90) * 1e6;
    let p99 = percentile(&samples, 0.99) * 1e6;
    let max = percentile(&samples, 1.0) * 1e6;
    let total_ms = elapsed.as_secs_f64() * 1000.0;
    if as_json {
        println!(
            "{}",
            bench_json(
                options.method.id(),
                keys,
                total_ms,
                [p50, p90, p99, max],
                checksum
            )
        );
    } else {
        println!("keys: {keys}");
        println!("total: {total_ms:.3} ms");
        println!("p50: {p50:.3} us");
        println!("p90: {p90:.3} us");
        println!("p99: {p99:.3} us");
        println!("max: {max:.3} us");
        println!("checksum: {checksum}");
    }
    match limit {
        Some(limit) if p99 > limit => {
            eprintln!("p99 {p99:.3} us exceeds the {limit:.3} us budget");
            ExitCode::FAILURE
        }
        Some(limit) => {
            if as_json {
                eprintln!("p99 within budget ({limit:.3} us)");
            } else {
                println!("p99 within budget ({limit:.3} us)");
            }
            ExitCode::SUCCESS
        }
        None => ExitCode::SUCCESS,
    }
}

/// Builds an engine from a method file, or from the built-in method.
fn load_method(path: Option<&std::path::Path>, options: Options) -> Result<Engine, String> {
    let Some(path) = path else {
        return Ok(Engine::new(options));
    };
    // The path is opened as given: a lossy string would name another file.
    let shown = path.display();
    let text = read_bounded(path)?;
    let method = drakey_methods::load(&text).map_err(|err| format!("{shown}: {err}"))?;
    Ok(Engine::from_spec(method.spec(), options))
}

/// Checks the text of one method file.
///
/// Returns the lines to print on standard output and the reason the file
/// fails, if it does. A warning is reported but only fails the file under
/// `strict`.
fn check_method_text(text: &str, strict: bool) -> (Vec<String>, Option<String>, Option<String>) {
    match drakey_methods::load(text) {
        Ok(method) => {
            let rules = method.spec.rules.len();
            let id = method.id.clone();
            let mut lines = vec![format!("ok: {} ({rules} rules)", method.id)];
            lines.extend(method.warnings.iter().map(|w| format!("warning: {w}")));
            let count = method.warnings.len();
            let failure =
                (strict && count > 0).then(|| format!("{count} warning(s) under --strict"));
            (lines, failure, Some(id))
        }
        Err(error) => (Vec::new(), Some(error.to_string()), None),
    }
}

/// Words the self-test types, with their expected text. They are fixed sample
/// words from the golden corpus, never the user's text.
const SELF_TEST: [(&str, &str); 4] = [
    ("vieejt", "việt"),
    ("tieengs", "tiếng"),
    ("khoong", "không"),
    ("nguwowif", "người"),
];

/// Types each sample word and returns how many came out as expected.
fn self_test() -> (usize, usize) {
    let mut engine = Engine::new(Options::default());
    let mut passed = 0usize;
    for (keys, expected) in SELF_TEST {
        engine.reset();
        if type_into(&mut engine, keys) == expected {
            passed += 1;
        }
    }
    (passed, SELF_TEST.len())
}

/// The fields shared by the text and JSON diagnostic reports.
#[derive(Debug, Default)]
struct DiagnoseReport {
    version: String,
    platform: String,
    self_test_passed: usize,
    self_test_total: usize,
    config_file: Option<String>,
    config_status: Option<&'static str>,
    config_warnings: usize,
    method_files_checked: Option<usize>,
    method_source_failures: usize,
    unreadable_method_dirs: usize,
    problems: usize,
}

/// Render a stable, path-redacted JSON report. Warning contents are omitted:
/// they can contain values from user configuration, while their count is enough
/// to make the report useful for issue triage.
fn diagnose_json(report: &DiagnoseReport) -> String {
    let config = match (report.config_file.as_deref(), report.config_status) {
        (Some(file), Some(status)) => format!(
            r#"{{"file":"{}","status":"{status}","warnings":{}}}"#,
            json::escape(file),
            report.config_warnings
        ),
        _ => "null".to_string(),
    };
    let method_sources = report
        .method_files_checked
        .map(|checked| {
            format!(
                r#"{{"files_checked":{checked},"failures":{},"unreadable_directories":{}}}"#,
                report.method_source_failures, report.unreadable_method_dirs
            )
        })
        .unwrap_or_else(|| "null".to_string());
    format!(
        r#"{{"schema":1,"drakey":"{}","platform":"{}","self_test":{{"passed":{},"total":{}}},"config":{},"method_sources":{},"problems":{}}}"#,
        json::escape(&report.version),
        json::escape(&report.platform),
        report.self_test_passed,
        report.self_test_total,
        config,
        method_sources,
        report.problems
    )
}

/// `drakey diagnose [--config F] [--json]`: a text-free report that is safe to
/// paste into an issue. Only the configuration's basename is reported.
fn cmd_diagnose(args: &[String]) -> ExitCode {
    const USAGE: &str = "usage: drakey diagnose [--config F] [--json]";
    let mut config_path: Option<String> = None;
    let mut as_json = false;
    let mut index = 0usize;
    while let Some(arg) = args.get(index).map(String::as_str) {
        if arg == "--json" {
            if as_json {
                eprintln!("error: --json may be specified only once\n{USAGE}");
                return ExitCode::FAILURE;
            }
            as_json = true;
            index += 1;
        } else if arg == "--config" {
            if config_path.is_some() {
                eprintln!("error: --config may be specified only once\n{USAGE}");
                return ExitCode::FAILURE;
            }
            let Some(path) = args.get(index + 1).filter(|path| !path.is_empty()) else {
                eprintln!("error: --config needs a path\n{USAGE}");
                return ExitCode::FAILURE;
            };
            config_path = Some(path.clone());
            index += 2;
        } else if let Some(path) = arg.strip_prefix("--config=") {
            if config_path.is_some() || path.is_empty() {
                eprintln!("error: invalid or repeated --config\n{USAGE}");
                return ExitCode::FAILURE;
            }
            config_path = Some(path.to_string());
            index += 1;
        } else {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    }

    let mut report = DiagnoseReport {
        version: drakey_core::version().to_string(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        ..DiagnoseReport::default()
    };
    let (self_test_passed, self_test_total) = self_test();
    report.self_test_passed = self_test_passed;
    report.self_test_total = self_test_total;
    if report.self_test_passed != report.self_test_total {
        report.problems += 1;
    }

    let mut plain_warnings = Vec::new();
    if let Some(path) = config_path {
        report.config_file = Some(
            std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        report.config_status = Some("invalid");
        let config = read_bounded(std::path::Path::new(&path))
            .and_then(|text| drakey_config::Config::load(&text).map_err(|error| error.to_string()));
        match config {
            Ok(loaded) => {
                report.config_status = Some("ok");
                report.config_warnings = loaded.warnings.len();
                plain_warnings = loaded.warnings;
                let config = loaded.config;
                let mut files = Vec::new();
                for dir in config_method_dirs(&path, &config) {
                    match method_files(&dir) {
                        Ok(found) => files.extend(found),
                        Err(_) => {
                            report.unreadable_method_dirs += 1;
                            report.problems += 1;
                        }
                    }
                }
                files.sort();
                files.dedup();
                let mut failed = 0usize;
                let mut checked_count = files.len();
                for file in &files {
                    let checked =
                        read_bounded(file).map(|text| check_method_text(&text, false).1.is_none());
                    if !matches!(checked, Ok(true)) {
                        failed += 1;
                    }
                }
                let mut selected = Vec::new();
                if let Some(named) = config.method_file.as_deref() {
                    selected.push(resolve_against(&path, named));
                }
                let profile_ids: Vec<&str> = config
                    .profiles
                    .iter()
                    .filter_map(|profile| profile.method_id.as_deref())
                    .collect();
                for profile in &config.profiles {
                    if let Some(named) = profile.method_file.as_deref() {
                        selected.push(resolve_against(&path, named));
                    }
                }
                selected.sort();
                selected.dedup();
                for file in selected {
                    if files.binary_search(&file).is_ok() {
                        continue;
                    }
                    checked_count += 1;
                    let checked =
                        read_bounded(&file).map(|text| check_method_text(&text, false).1.is_none());
                    if !matches!(checked, Ok(true)) {
                        failed += 1;
                    }
                }
                if config.method_file.is_some() && config.method_id.is_some() {
                    failed += 1;
                }
                if let Some(id) = config.method_id.as_deref() {
                    if method_file_for_id(&path, &config, id).is_err() {
                        failed += 1;
                    }
                }
                for id in profile_ids {
                    if method_file_for_id(&path, &config, id).is_err() {
                        failed += 1;
                    }
                }
                report.method_files_checked = Some(checked_count);
                report.method_source_failures = failed;
                report.problems += failed;
            }
            Err(_) => report.problems += 1,
        }
    }

    if as_json {
        println!("{}", diagnose_json(&report));
    } else {
        println!("drakey: {}", report.version);
        println!("platform: {}", report.platform);
        println!(
            "self-test: {}/{} sample words typed as expected",
            report.self_test_passed, report.self_test_total
        );
        for warning in &plain_warnings {
            println!("config warning: {warning}");
        }
        if let (Some(file), Some(status)) = (report.config_file.as_deref(), report.config_status) {
            println!("config {file}: {status}");
        }
        for _ in 0..report.unreadable_method_dirs {
            println!("method files: a configured directory cannot be read");
        }
        if let Some(checked) = report.method_files_checked {
            println!(
                "method files: {checked} checked, {} failing",
                report.method_source_failures
            );
        }
    }
    if report.problems == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `drakey methods [--config F]`: the built-in methods, then, when the
/// configuration names a `method_dir`, every method file in it with its check.
fn cmd_methods(args: &[String]) -> ExitCode {
    let config_path = match args {
        [] => None,
        [flag, path] if flag == "--config" => Some(path.clone()),
        _ => {
            eprintln!("usage: drakey methods [--config F]");
            return ExitCode::FAILURE;
        }
    };
    for method in [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ] {
        println!("{}", method.id());
    }
    let Some(path) = config_path else {
        return ExitCode::SUCCESS;
    };
    let config = match load_config(&path) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let dirs = config_method_dirs(&path, &config);
    if dirs.is_empty() {
        eprintln!("note: {path} sets no method_dir and has no methods directory");
        return ExitCode::SUCCESS;
    }
    let mut failures = 0usize;
    let mut files = Vec::new();
    for dir in &dirs {
        match method_files(dir) {
            Ok(found) if found.is_empty() => {
                eprintln!("note: {} holds no method files", dir.display())
            }
            Ok(found) => files.extend(found),
            Err(message) => {
                eprintln!("error: {message}");
                failures += 1;
            }
        }
    }
    files.sort();
    files.dedup();
    let mut ids: std::collections::BTreeMap<String, std::path::PathBuf> =
        std::collections::BTreeMap::new();
    for file in &files {
        let text = match read_bounded(file) {
            Ok(text) => text,
            Err(err) => {
                eprintln!("{}: cannot read the file: {err}", file.display());
                failures += 1;
                continue;
            }
        };
        let (lines, failure, id) = check_method_text(&text, false);
        for line in lines {
            println!("{}: {line}", file.display());
        }
        if let Some(reason) = failure {
            eprintln!("{}: {reason}", file.display());
            failures += 1;
        }
        if let Some(id) = id {
            if let Some(previous) = ids.get(&id) {
                eprintln!(
                    "{}: duplicate method id {id:?}; also defined by {}",
                    file.display(),
                    previous.display()
                );
                failures += 1;
            } else {
                ids.insert(id, file.clone());
            }
        }
    }
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The directories of method files a configuration names: its `method_dir`, then
/// the `methods` directory beside the file when that exists (spec 08 §3).
fn config_method_dirs(
    config_path: &str,
    config: &drakey_config::Config,
) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(named) = config.method_dir.as_deref() {
        dirs.push(resolve_against(config_path, named));
    }
    let implicit = resolve_against(config_path, "methods");
    if implicit.is_dir() && !dirs.contains(&implicit) {
        dirs.push(implicit);
    }
    dirs
}

/// The method file that defines the method `id`.
///
/// The configured `method_dir` is searched first, then the `methods` directory
/// beside the configuration file. Files that do not load are skipped here;
/// `drakey methods --config` reports them.
fn method_file_for_id(
    config_path: &str,
    config: &drakey_config::Config,
    id: &str,
) -> Result<std::path::PathBuf, String> {
    let mut found = None;
    for dir in config_method_dirs(config_path, config) {
        for file in method_files(&dir)? {
            let Ok(text) = read_bounded(&file) else {
                continue;
            };
            if let Ok(method) = drakey_methods::load(&text) {
                if method.id == id {
                    if found.is_some() {
                        return Err(format!(
                            "multiple method files define the method {id:?}; select one with 'method_file'"
                        ));
                    }
                    found = Some(file);
                }
            }
        }
    }
    found.ok_or_else(|| format!("no method file defines the method {id:?}"))
}

/// Validates every method source selected by a configuration or one of its profiles.
fn validate_config_methods(
    config_path: &str,
    config: &drakey_config::Config,
) -> Result<(), String> {
    if config.method_file.is_some() && config.method_id.is_some() {
        return Err("use a method id or a method_file, not both".to_string());
    }
    let mut explicit_files = Vec::new();
    let mut method_ids = std::collections::BTreeSet::new();
    if let Some(named) = config.method_file.as_deref() {
        explicit_files.push(resolve_against(config_path, named));
    }
    if let Some(id) = config.method_id.as_deref() {
        method_ids.insert(id.to_owned());
    }
    for profile in &config.profiles {
        if let Some(named) = profile.method_file.as_deref() {
            explicit_files.push(resolve_against(config_path, named));
        }
        if let Some(id) = profile.method_id.as_deref() {
            method_ids.insert(id.to_owned());
        }
    }
    explicit_files.sort();
    explicit_files.dedup();
    for file in explicit_files {
        let text = read_bounded(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        drakey_methods::load(&text).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    for id in method_ids {
        method_file_for_id(config_path, config, &id)?;
    }
    Ok(())
}

/// The method files of a directory, in name order.
///
/// The paths stay as the file system gave them: a name that is not UTF-8 is
/// still read under its own name. `display()` is for messages only.
fn method_files(dir: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let shown = dir.display();
    let entries = std::fs::read_dir(dir).map_err(|err| format!("cannot read {shown}: {err}"))?;
    let mut paths = Vec::new();
    let mut entry_count = 0usize;
    for entry in entries {
        entry_count += 1;
        if entry_count > MAX_METHOD_DIR_ENTRIES {
            return Err(format!(
                "{shown}: directory exceeds the {MAX_METHOD_DIR_ENTRIES}-entry limit"
            ));
        }
        let entry = entry.map_err(|err| format!("cannot read an entry in {shown}: {err}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
            if paths.len() == MAX_METHOD_FILES {
                return Err(format!(
                    "{shown}: directory exceeds the {MAX_METHOD_FILES}-method-file limit"
                ));
            }
            paths.push(path);
        }
    }
    Ok(method_paths(paths))
}

/// Keeps the `.toml` paths and puts them in order. The extension is matched
/// exactly: a file named `.TOML` is not a method file on every system.
fn method_paths(mut paths: Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    paths.retain(|path| path.extension().and_then(|ext| ext.to_str()) == Some("toml"));
    paths.sort();
    paths
}

/// `drakey method check [--strict] <file>...`: read a method file and report
/// what is wrong with it.
fn cmd_method(args: &[String]) -> ExitCode {
    const USAGE: &str = "usage: drakey method check [--strict] <method.toml>...";
    if args.first().map(String::as_str) != Some("check") {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let strict = args.iter().any(|arg| arg == "--strict");
    let paths: Vec<&String> = args
        .iter()
        .skip(1)
        .filter(|arg| arg.as_str() != "--strict")
        .collect();
    if paths.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let mut failures = 0usize;
    for path in paths {
        let text = match read_bounded(std::path::Path::new(path)) {
            Ok(text) => text,
            Err(err) => {
                eprintln!("{path}: cannot read the file: {err}");
                failures += 1;
                continue;
            }
        };
        let (lines, failure, _) = check_method_text(&text, strict);
        for line in lines {
            println!("{path}: {line}");
        }
        if let Some(reason) = failure {
            eprintln!("{path}: {reason}");
            failures += 1;
        }
    }
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Resolves a path of the configuration file against its directory.
///
/// The result is normalized: a `..` that walks back out of a directory is
/// removed, so the path that is printed is the path the user knows. A `..`
/// that climbs above a relative start is kept, and a path that stays absolute
/// keeps its root.
fn resolve_against(config_path: &str, named: &str) -> std::path::PathBuf {
    use std::path::{Component, PathBuf};
    let path = std::path::Path::new(config_path);
    let base = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::new(),
    };
    let joined = base.join(named);
    // A `..` removes only a normal name before it. It never removes a `..`
    // that was kept, and it never goes above the root.
    let mut kept: Vec<Component<'_>> = Vec::new();
    for component in joined.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match kept.last() {
                Some(Component::Normal(_)) => {
                    kept.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => kept.push(component),
            },
            other => kept.push(other),
        }
    }
    let mut resolved = PathBuf::new();
    for component in kept {
        resolved.push(component.as_os_str());
    }
    resolved
}

/// The largest configuration, method or text-expansion file the tools read.
/// A real file is a few kilobytes; the bound stops a wrong path (a log, a disk
/// image) from filling memory before the file is refused.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Larger allowance for transcript corpora and streamed text operations.
const MAX_TRANSCRIPT_BYTES: u64 = 64 * 1024 * 1024;
/// Bound entries before collecting or parsing a user-configured methods directory.
const MAX_METHOD_DIR_ENTRIES: usize = 4096;
const MAX_METHOD_FILES: usize = 256;

/// Reads a configuration, method or text-expansion file, refusing one larger
/// than [`MAX_FILE_BYTES`].
fn read_bounded(path: &std::path::Path) -> Result<String, String> {
    read_bounded_with_limit(path, MAX_FILE_BYTES)
}

fn read_bounded_with_limit(path: &std::path::Path, limit: u64) -> Result<String, String> {
    let shown = path.display();
    let file = std::fs::File::open(path).map_err(|err| format!("cannot read {shown}: {err}"))?;
    read_reader_bounded(file, limit).map_err(|err| format!("cannot read {shown}: {err}"))
}

fn read_stdin_bounded(input: impl std::io::Read, limit: u64) -> Result<String, String> {
    read_reader_bounded(input, limit)
}

fn read_reader_bounded(input: impl std::io::Read, limit: u64) -> Result<String, String> {
    use std::io::Read;
    let mut text = String::new();
    // One byte past the bound distinguishes an exactly-full input from a
    // truncated oversized input without ever buffering the rest.
    input
        .take(limit.saturating_add(1))
        .read_to_string(&mut text)
        .map_err(|err| err.to_string())?;
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > limit {
        return Err(format!("input exceeds {limit} bytes"));
    }
    Ok(text)
}

/// Reads a configuration file.
fn load_config(path: &str) -> Result<drakey_config::Config, String> {
    let text = read_bounded(std::path::Path::new(path))?;
    let loaded = drakey_config::Config::load(&text).map_err(|err| format!("{path}: {err}"))?;
    for warning in &loaded.warnings {
        eprintln!("warning: {path}: {warning}");
    }
    Ok(loaded.config)
}

/// Reads a text-expansion file (`--macros`).
fn load_macros(path: &str) -> Result<drakey_core::Macros, String> {
    let text = read_bounded(std::path::Path::new(path))?;
    drakey_config::parse_macros(&text).map_err(|err| format!("{path}: {}", err.message))
}

/// `drakey macros check <file>...`: report whether each text-expansion file is
/// valid, and how many expansions it defines.
fn cmd_macros(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) != Some("check") || args.len() < 2 {
        eprintln!("usage: drakey macros check <macros.toml>...");
        return ExitCode::FAILURE;
    }
    let mut failures = 0usize;
    for path in args.iter().skip(1) {
        match load_macros(path) {
            Ok(macros) => println!("macros {path}: ok ({} expansions)", macros.len()),
            Err(message) => {
                eprintln!("error: {message}");
                failures += 1;
            }
        }
    }
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `drakey config check|show <file>...`: read a configuration file and
/// report what it says or what is wrong with it.
fn cmd_config(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("check") => cmd_config_check(args.get(1..).unwrap_or(&[])),
        Some("show") => cmd_config_show(args.get(1..).unwrap_or(&[])),
        _ => {
            eprintln!("usage: drakey config check|show <config.toml>...");
            ExitCode::FAILURE
        }
    }
}

/// `drakey config check <file>...`: read the files and report the problems.
fn cmd_config_check(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("usage: drakey config check <config.toml>...");
        return ExitCode::FAILURE;
    }
    let mut failures = 0usize;
    for path in args {
        match load_config(path) {
            Ok(config) => match validate_config_methods(path, &config) {
                Ok(()) => println!(
                    "{path}: ok: schema {}, {} application rules",
                    config.schema,
                    config.rules.len()
                ),
                Err(message) => {
                    eprintln!("error: {path}: {message}");
                    failures += 1;
                }
            },
            Err(message) => {
                eprintln!("{message}");
                failures += 1;
            }
        }
    }
    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `drakey config show <file> [--profile <name>]`: print the settings the
/// file describes.
fn cmd_config_show(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: drakey config show <config.toml> [--profile <name>]");
        return ExitCode::FAILURE;
    };
    let mut profile: Option<String> = None;
    let mut index = 1;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if let Some(value) = arg.strip_prefix("--profile=") {
            profile = Some(value.to_string());
            index += 1;
        } else if arg == "--profile" {
            if let Some(value) = args.get(index + 1) {
                profile = Some(value.clone());
            }
            index += 2;
        } else {
            eprintln!("error: unknown option {arg:?}");
            return ExitCode::FAILURE;
        }
    }
    let config = match load_config(path) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let config = match profile.as_deref() {
        Some(name) => match config.with_profile(name) {
            Ok(config) => config,
            Err(error) => {
                eprintln!("error: {path}: {error}");
                return ExitCode::FAILURE;
            }
        },
        None => config,
    };
    println!("schema: {}", config.schema);
    println!("method: {}", config.method.id());
    if let Some(id) = &config.method_id {
        println!("method_id: {id}");
    }
    if let Some(method_file) = &config.method_file {
        println!(
            "method_file: {}",
            resolve_against(path, method_file).display()
        );
    }
    println!("tone_style: {}", config.tone_style.name());
    println!("inline_edit: {}", config.inline_edit.name());
    println!("unicode: {}", config.unicode.name());
    println!("max_token_chars: {}", config.max_token_chars);
    for entry in &config.profiles {
        println!("profile: {}", entry.name);
    }
    for rule in &config.rules {
        println!("app: {}", rule.name);
        println!("  enabled: {}", rule.enabled);
        if let Some(method) = rule.method {
            println!("  method: {}", method.id());
        }
        println!("  preedit: {}", rule.preedit);
        if let Some(reason) = &rule.reason {
            println!("  reason: {reason}");
        }
    }
    ExitCode::SUCCESS
}

/// `drakey apps <policy.toml>`: read the application policy and list the
/// applications that must compose in a preedit window.
fn cmd_apps(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: drakey apps <policy.toml>");
        return ExitCode::FAILURE;
    };
    let text = match read_bounded(std::path::Path::new(path)) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("error: cannot read {path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    match drakey_session::AppPolicy::load(&text) {
        Ok((policy, warnings)) => {
            for warning in &warnings {
                eprintln!("warning: {path}: {warning}");
            }
            println!("{path}: ok: {} applications", policy.entries().len());
            for entry in policy.entries() {
                match &entry.reason {
                    Some(reason) => println!("  {}: {reason}", entry.name),
                    None => println!("  {}", entry.name),
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{path}: {error}");
            ExitCode::FAILURE
        }
    }
}

const MAX_VALIDATE_INPUT_BYTES: usize = 1024 * 1024;
const MAX_VALIDATE_WORD_CHARS: usize = 256;

fn validate_batch(input: &str, as_json: bool) -> (String, bool) {
    let mut output = String::new();
    let mut all_valid = true;
    for (index, raw) in input.lines().enumerate() {
        if raw.is_empty() {
            continue;
        }
        let valid = raw.chars().count() <= MAX_VALIDATE_WORD_CHARS
            && drakey_core::Word::parse(raw).is_valid_syllable();
        all_valid &= valid;
        if as_json {
            output.push_str(&format!(
                "{{\"line\":{},\"word\":\"{}\",\"valid\":{valid}}}\n",
                index + 1,
                json::escape(raw)
            ));
        } else {
            let result = if raw.chars().count() > MAX_VALIDATE_WORD_CHARS {
                "invalid (over 256 characters)"
            } else if valid {
                "valid"
            } else {
                "invalid"
            };
            output.push_str(&format!("line {}: {raw}: {result}\n", index + 1));
        }
    }
    (output, all_valid)
}

fn cmd_validate(args: &[String]) -> ExitCode {
    let mut stdin_mode = false;
    let mut as_json = false;
    let mut word = None;
    for arg in args {
        match arg.as_str() {
            "--stdin" if !stdin_mode => stdin_mode = true,
            "--json" if !as_json => as_json = true,
            value if value.starts_with('-') => {
                eprintln!("usage: drakey validate <word> | drakey validate --stdin [--json]");
                return ExitCode::FAILURE;
            }
            value if word.is_none() => word = Some(value),
            _ => {
                eprintln!("usage: drakey validate <word> | drakey validate --stdin [--json]");
                return ExitCode::FAILURE;
            }
        }
    }
    if stdin_mode == word.is_some() || (as_json && !stdin_mode) {
        eprintln!("usage: drakey validate <word> | drakey validate --stdin [--json]");
        return ExitCode::FAILURE;
    }
    let (output, all_valid) = if stdin_mode {
        use std::io::Read;
        let mut input = String::new();
        let read = std::io::stdin()
            .take((MAX_VALIDATE_INPUT_BYTES + 1) as u64)
            .read_to_string(&mut input);
        if let Err(error) = read {
            eprintln!("error: cannot read standard input: {error}");
            return ExitCode::FAILURE;
        }
        if input.len() > MAX_VALIDATE_INPUT_BYTES {
            eprintln!("error: standard input exceeds {MAX_VALIDATE_INPUT_BYTES} bytes");
            return ExitCode::FAILURE;
        }
        validate_batch(&input, as_json)
    } else {
        let value = word.unwrap_or_default();
        let valid = value.chars().count() <= MAX_VALIDATE_WORD_CHARS
            && drakey_core::Word::parse(value).is_valid_syllable();
        if as_json {
            eprintln!("--json is available with --stdin only");
            return ExitCode::FAILURE;
        }
        (
            format!("{value}: {}\n", if valid { "valid" } else { "invalid" }),
            valid,
        )
    };
    print!("{output}");
    if all_valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::{
        bench_json, check_method_text, describe, diagnose_json, expected_effects,
        method_file_for_id, method_paths, percentile, replay_input, resolve_against, self_test,
        type_into, type_lines, validate_batch, validate_config_methods, DiagnoseReport,
        ReplayInput,
    };
    use drakey_core::{Action, Engine, Options};

    #[test]
    fn replay_inputs_accept_characters_and_supported_editing_keys_only() {
        let parse =
            |source: &str| super::json::parse(source).and_then(|value| replay_input(&value));
        assert_eq!(
            parse(r#"{"key":{"ch":"é"}}"#),
            Ok(ReplayInput::Character('é'))
        );
        assert_eq!(
            parse(r#"{"key":{"code":"backspace"}}"#),
            Ok(ReplayInput::Backspace)
        );
        assert_eq!(
            parse(r#"{"key":{"code":"escape"}}"#),
            Ok(ReplayInput::Escape)
        );
        assert!(parse(r#"{"key":{"ch":"a","code":"escape"}}"#).is_err());
        assert!(parse(r#"{"key":{"code":"delete"}}"#).is_err());
        assert!(parse(r#"{"key":{"ch":"ab"}}"#).is_err());
    }

    #[test]
    fn diagnostic_json_is_valid_and_does_not_include_full_paths_or_warning_text() {
        let report = DiagnoseReport {
            version: "0.1.0".to_string(),
            platform: "linux-x86_64".to_string(),
            self_test_passed: 8,
            self_test_total: 8,
            config_file: Some("drakey.toml".to_string()),
            config_status: Some("ok"),
            config_warnings: 1,
            method_files_checked: Some(2),
            method_source_failures: 0,
            unreadable_method_dirs: 0,
            problems: 0,
        };
        let output = diagnose_json(&report);
        assert!(super::json::parse(&output).is_ok(), "{output}");
        assert!(!output.contains("/home/"), "{output}");
        assert!(!output.contains("private config warning"), "{output}");
        assert!(output.contains(r#""warnings":1"#), "{output}");
    }

    #[test]
    fn batch_validation_reports_every_line_and_fails_if_any_word_is_invalid() {
        let (text, all_valid) = validate_batch("việt\nnam\nhello\n", false);
        assert!(!all_valid);
        assert_eq!(
            text,
            "line 1: việt: valid\nline 2: nam: valid\nline 3: hello: invalid\n"
        );
        let (json, all_valid) = validate_batch("việt\n", true);
        assert!(all_valid);
        assert_eq!(json, "{\"line\":1,\"word\":\"việt\",\"valid\":true}\n");

        let (json, all_valid) = validate_batch("việt\n\nnam\n", true);
        assert!(all_valid);
        assert_eq!(
            json,
            "{\"line\":1,\"word\":\"việt\",\"valid\":true}\n{\"line\":3,\"word\":\"nam\",\"valid\":true}\n"
        );
    }

    #[test]
    fn batch_validation_bounds_each_word_before_parsing() {
        let long = "a".repeat(super::MAX_VALIDATE_WORD_CHARS + 1);
        let (text, all_valid) = validate_batch(&format!("{long}\n"), false);
        assert!(!all_valid);
        assert!(text.ends_with("invalid (over 256 characters)\n"));
    }

    #[test]
    fn stdin_lines_are_independent_words() {
        // `aa` leaves the engine with an open `a`; the next line must not
        // see it, so the second line is typed as a plain `a`.
        let mut engine = Engine::new(Options::default());
        assert_eq!(type_lines(&mut engine, "aa\na\n"), vec!["â", "a"]);
        assert_eq!(type_lines(&mut engine, "vieejt nam\n"), vec!["việt nam"]);
    }

    #[test]
    fn the_shell_types_each_line_and_stops_at_quit() {
        let mut engine = Engine::new(Options::default());
        let input = std::io::Cursor::new("vieejt\naa\nvieejt nam\n:quit\nvieejt\n");
        let mut out = Vec::new();
        let mut prompt = Vec::new();
        let result = super::run_shell(&mut engine, input, &mut out, &mut prompt);
        assert!(result.is_ok(), "{result:?}");
        // The line after `:quit` is never read, and `aa` does not carry over.
        let text = String::from_utf8(out).expect("utf-8");
        assert_eq!(text, "việt\nâ\nviệt nam\n");
        let prompt = String::from_utf8(prompt).expect("utf-8");
        assert!(prompt.starts_with("drakey> "));
    }

    #[test]
    fn the_shell_ends_cleanly_at_the_end_of_input() {
        let mut engine = Engine::new(Options::default());
        let mut out = Vec::new();
        let mut prompt = Vec::new();
        let input = std::io::Cursor::new("vieejt");
        let result = super::run_shell(&mut engine, input, &mut out, &mut prompt);
        assert!(result.is_ok(), "{result:?}");
        let text = String::from_utf8(out).expect("utf-8");
        assert_eq!(text, "việt\n");
    }

    #[test]
    fn type_into_matches_engine() {
        let mut engine = Engine::new(Options::default());
        assert_eq!(type_into(&mut engine, "vieejt"), "việt");
    }

    #[test]
    fn describe_normalises_actions() {
        assert_eq!(describe(&Action::PassThrough).len(), 1);
        let insert = describe(&Action::Replace {
            before: 0,
            text: "a".to_string(),
        });
        assert_eq!(insert.first().map(|e| e.0.as_str()), Some("insert"));
        let replace = describe(&Action::Replace {
            before: 2,
            text: "ệt".to_string(),
        });
        assert_eq!(replace.first().map(|e| e.0.as_str()), Some("replace"));
    }

    #[test]
    fn replay_expected_effects_are_strict_and_can_assert_an_empty_list() {
        let empty = super::json::parse("{\"effects\":[]}").expect("valid JSON");
        assert_eq!(
            expected_effects(&empty).expect("valid effects"),
            Some(vec![])
        );

        let replace =
            super::json::parse("{\"effects\":[{\"t\":\"replace\",\"del\":2,\"text\":\"é\"}]}")
                .expect("valid JSON");
        assert_eq!(
            expected_effects(&replace).expect("valid effects"),
            Some(vec![("replace".into(), 2, "é".into())])
        );

        for input in [
            "{\"effects\":null}",
            "{\"effects\":[{}]}",
            "{\"effects\":[{\"t\":\"mystery\"}]}",
            "{\"effects\":[{\"t\":\"replace\"}]}",
            "{\"effects\":[{\"t\":\"pass\",\"del\":-1}]}",
            "{\"effects\":[{\"t\":\"insert\",\"text\":false}]}",
        ] {
            let value = super::json::parse(input).expect("valid JSON syntax");
            assert!(expected_effects(&value).is_err(), "accepted {input}");
        }
    }

    #[test]
    fn bench_json_is_one_stable_line() {
        let line = bench_json("telex", 100, 1.5, [1.0, 2.0, 3.0, 4.0], 42);
        assert!(line.starts_with("{\"method\":\"telex\""));
        assert!(line.contains("\"p99_us\":3.000"));
        assert!(line.contains("\"checksum\":42"));
        assert!(!line.contains('\n'));
    }

    #[test]
    fn the_unicode_form_is_an_option() {
        let args: Vec<String> = ["--nfd", "vieejt"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let (options, positional) = super::parse_options(&args).expect("valid options");
        assert_eq!(options.unicode, drakey_core::UnicodeForm::Nfd);
        assert_eq!(positional, vec!["vieejt".to_string()]);
        let mut engine = Engine::new(options);
        assert_eq!(type_into(&mut engine, "vieejt"), "vie\u{0323}\u{0302}t");
    }

    #[test]
    fn invalid_option_values_and_missing_values_are_errors() {
        for args in [
            vec!["--method"],
            vec!["--method=nope"],
            vec!["--unicode", "utf16"],
        ] {
            let args = args.into_iter().map(str::to_string).collect::<Vec<_>>();
            assert!(super::parse_options(&args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn a_configuration_file_sets_the_base_of_the_options() {
        let args: Vec<String> = ["--method", "vni", "vieejt"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let base = drakey_core::Options {
            method: drakey_core::Method::Telex,
            ..drakey_core::Options::default()
        };
        let (options, positional) = super::parse_options_with(&args, base).expect("valid options");
        // The flag wins over the base.
        assert_eq!(options.method, drakey_core::Method::Vni);
        assert_eq!(positional, vec!["vieejt".to_string()]);
    }

    // A tone rule on a vowel key is a warning: the vowel never reaches the word.
    const METHOD_WITH_A_WARNING: &str = concat!(
        "schema = 1\n",
        "id = \"demo\"\n",
        "\n",
        "[[rule]]\n",
        "key = \"a\"\n",
        "kind = \"tone\"\n",
        "tone = \"acute\"\n",
        "priority = 100\n",
    );
    const CLEAN_METHOD: &str = concat!(
        "schema = 1\n",
        "id = \"demo\"\n",
        "\n",
        "[[rule]]\n",
        "key = \"s\"\n",
        "kind = \"tone\"\n",
        "tone = \"acute\"\n",
        "priority = 100\n",
    );

    #[test]
    fn a_warning_is_reported_but_not_fatal_without_strict() {
        let (lines, failure, id) = check_method_text(METHOD_WITH_A_WARNING, false);
        assert!(failure.is_none());
        assert_eq!(id.as_deref(), Some("demo"));
        assert!(lines.iter().any(|line| line.starts_with("warning: ")));
    }

    #[test]
    fn a_warning_is_fatal_under_strict() {
        let (lines, failure, _) = check_method_text(METHOD_WITH_A_WARNING, true);
        assert!(failure.is_some());
        assert!(lines.iter().any(|line| line.starts_with("warning: ")));
    }

    #[test]
    fn a_clean_method_passes_under_strict() {
        let (lines, failure, _) = check_method_text(CLEAN_METHOD, true);
        assert!(failure.is_none());
        assert!(!lines.iter().any(|line| line.starts_with("warning: ")));
    }

    // macOS (APFS) refuses to create a file whose name is not UTF-8, so the
    // fixture cannot exist there; Linux and other Unix systems allow it.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_method_file_with_a_non_utf8_name_loads_under_that_name() {
        use std::os::unix::ffi::OsStrExt;
        // Imported here, not with the module: only this unix-only test uses it.
        use super::load_method;
        let root = std::env::temp_dir().join(format!("drakey-nonutf8-{}", std::process::id()));
        let methods = root.join("methods");
        std::fs::create_dir_all(&methods).expect("directory");
        let file = methods.join(std::ffi::OsStr::from_bytes(b"mine\xff.toml"));
        std::fs::write(
            &file,
            "schema = 1\nid = \"mine\"\n\n[[rule]]\nkey = \"z\"\nkind = \"remove_all\"\n",
        )
        .expect("write");
        let config =
            drakey_config::Config::parse("schema = 1\nmethod = \"mine\"\n").expect("config");
        let config_path = root.join("drakey.toml");
        let found = method_file_for_id(config_path.to_str().expect("utf-8"), &config, "mine");
        let loaded = found.and_then(|path| load_method(Some(path.as_path()), Options::default()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(loaded.is_ok(), "{:?}", loaded.err());
    }

    #[test]
    fn a_macros_file_expands_words_when_typed() {
        let root = std::env::temp_dir().join(format!("drakey-macros-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        let file = root.join("macros.toml");
        std::fs::write(
            &file,
            "schema = 1\n[[macro]]\nkey = \"vn\"\ntext = \"Việt Nam\"\n",
        )
        .expect("write");
        let path = file.to_str().expect("utf-8").to_string();
        let loaded = super::load_macros(&path);
        let _ = std::fs::remove_dir_all(&root);
        let mut engine = Engine::new(Options::default());
        engine.set_macros(loaded.expect("loads"));
        assert_eq!(type_into(&mut engine, "vn "), "Việt Nam ");
    }

    #[test]
    fn a_file_larger_than_the_bound_is_refused_before_it_is_parsed() {
        let root = std::env::temp_dir().join(format!("drakey-bound-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        let large = root.join("large.toml");
        let exact = root.join("exact.toml");
        let bound = usize::try_from(super::MAX_FILE_BYTES).unwrap_or(0);
        std::fs::write(&large, "#".repeat(bound + 1)).expect("write");
        std::fs::write(&exact, "#".repeat(bound)).expect("write");
        let refused = super::read_bounded(&large);
        let accepted = super::read_bounded(&exact);
        let _ = std::fs::remove_dir_all(&root);
        let message = refused.expect_err("larger than the bound");
        assert!(message.contains("exceeds"), "{message}");
        assert!(accepted.is_ok(), "a file of exactly the bound is read");
    }

    #[test]
    fn a_missing_macros_file_is_reported_by_name() {
        let error = super::load_macros("/nonexistent-drakey/macros.toml").expect_err("missing");
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn a_method_id_is_found_in_the_implicit_methods_directory() {
        let root = std::env::temp_dir().join(format!("drakey-id-{}", std::process::id()));
        let methods = root.join("methods");
        std::fs::create_dir_all(&methods).expect("directory");
        let file = methods.join("mine.toml");
        std::fs::write(
            &file,
            "schema = 1\nid = \"mine\"\n\n[[rule]]\nkey = \"z\"\nkind = \"remove_all\"\n",
        )
        .expect("write");
        let config =
            drakey_config::Config::parse("schema = 1\nmethod = \"mine\"\n").expect("config");
        let config_path = root.join("drakey.toml");
        let found = method_file_for_id(config_path.to_str().expect("utf-8"), &config, "mine");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found.expect("found"), file);
    }

    #[test]
    fn duplicate_method_ids_are_rejected_instead_of_choosing_a_file() {
        let root = std::env::temp_dir().join(format!("drakey-duplicate-id-{}", std::process::id()));
        let methods = root.join("methods");
        std::fs::create_dir_all(&methods).expect("directory");
        let method =
            "schema = 1\nid = \"same\"\n\n[[rule]]\nkey = \"z\"\nkind = \"insert\"\ntext = \"q\"\n";
        std::fs::write(methods.join("one.toml"), method).expect("first method");
        std::fs::write(methods.join("two.toml"), method).expect("second method");
        let config = drakey_config::Config::parse(
            "schema = 1\nmethod = \"same\"\nmethod_dir = \"methods\"\n",
        )
        .expect("config");
        let config_path = root.join("drakey.toml");
        let result = method_file_for_id(config_path.to_str().expect("utf-8"), &config, "same");
        let _ = std::fs::remove_dir_all(&root);
        let error = result.expect_err("ambiguous method IDs must be refused");
        assert!(error.contains("multiple method files"), "{error}");
    }

    #[test]
    fn config_method_validation_checks_ids_once_and_rejects_ambiguity() {
        let root = std::env::temp_dir().join(format!(
            "drakey-config-method-validation-{}",
            std::process::id()
        ));
        let methods = root.join("methods");
        std::fs::create_dir_all(&methods).expect("directory");
        let method =
            "schema = 1\nid = \"same\"\n\n[[rule]]\nkey = \"z\"\nkind = \"insert\"\ntext = \"q\"\n";
        std::fs::write(methods.join("one.toml"), method).expect("method");
        let config = drakey_config::Config::parse(
            "schema = 1\nmethod = \"same\"\nmethod_dir = \"methods\"\n\n[[profile]]\nname = \"again\"\nmethod = \"same\"\n",
        )
        .expect("config");
        let config_path = root.join("drakey.toml");
        let path = config_path.to_str().expect("utf-8");
        let valid = validate_config_methods(path, &config);
        std::fs::write(methods.join("two.toml"), method).expect("duplicate method");
        let ambiguous = validate_config_methods(path, &config);
        let _ = std::fs::remove_dir_all(&root);
        assert!(valid.is_ok(), "{valid:?}");
        let error = ambiguous.expect_err("duplicate IDs must be rejected");
        assert!(error.contains("multiple method files"), "{error}");
    }

    #[test]
    fn config_method_validation_checks_profile_method_files() {
        let root = std::env::temp_dir().join(format!(
            "drakey-config-profile-method-file-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("directory");
        let config = drakey_config::Config::parse(
            "schema = 1\n\n[[profile]]\nname = \"custom\"\nmethod_file = \"missing.toml\"\n",
        )
        .expect("config");
        let config_path = root.join("drakey.toml");
        let result = validate_config_methods(config_path.to_str().expect("utf-8"), &config);
        let _ = std::fs::remove_dir_all(&root);
        assert!(result
            .expect_err("missing profile file")
            .contains("missing.toml"));
    }

    #[test]
    fn a_method_id_with_no_file_is_an_error() {
        let config =
            drakey_config::Config::parse("schema = 1\nmethod = \"nobody\"\n").expect("config");
        let error = method_file_for_id("/nonexistent-drakey/drakey.toml", &config, "nobody");
        assert!(error.expect_err("no file").contains("nobody"));
    }

    #[test]
    fn bounded_reader_accepts_the_limit_and_refuses_one_extra_byte() {
        let exact = super::read_reader_bounded(std::io::Cursor::new(b"abcd"), 4);
        let oversized = super::read_reader_bounded(std::io::Cursor::new(b"abcde"), 4);
        assert!(matches!(&exact, Ok(value) if value == "abcd"));
        assert!(oversized.unwrap_err().contains("exceeds 4 bytes"));
    }

    #[test]
    fn method_directory_rejects_too_many_toml_files() {
        let root = std::env::temp_dir().join(format!("drakey-many-methods-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        for index in 0..super::MAX_METHOD_FILES {
            std::fs::write(root.join(format!("method-{index}.toml")), "").expect("create method");
        }
        let at_limit = super::method_files(&root);
        std::fs::write(root.join("method-one-too-many.toml"), "").expect("create extra method");
        let over_limit = super::method_files(&root);
        let _ = std::fs::remove_dir_all(&root);
        assert!(at_limit.is_ok(), "256 method files are accepted");
        assert!(over_limit.unwrap_err().contains("method-file limit"));
    }

    #[test]
    fn method_directory_enforces_the_total_entry_limit() {
        let root = std::env::temp_dir().join(format!("drakey-many-entries-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        for index in 0..super::MAX_METHOD_DIR_ENTRIES {
            std::fs::write(root.join(format!("entry-{index}.txt")), "").expect("create entry");
        }
        let at_limit = super::method_files(&root);
        std::fs::write(root.join("one-too-many.txt"), "").expect("create extra entry");
        let over_limit = super::method_files(&root);
        let _ = std::fs::remove_dir_all(&root);
        assert!(at_limit.is_ok(), "4096 entries are accepted");
        assert!(over_limit.unwrap_err().contains("entry limit"));
    }

    #[test]
    fn method_paths_keeps_the_toml_files_in_order() {
        let paths = ["b.toml", "notes.txt", "a.toml", "c.TOML", "no-extension"]
            .iter()
            .map(|name| std::path::PathBuf::from(*name))
            .collect();
        let kept: Vec<String> = method_paths(paths)
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        assert_eq!(kept, vec!["a.toml".to_string(), "b.toml".to_string()]);
    }

    #[test]
    fn resolve_against_keeps_each_unresolved_parent() {
        // The comparison is by path components, so it holds on every platform.
        let cases = [
            ("dir/config.toml", "../../methods", "../methods"),
            ("config.toml", "../methods", "../methods"),
            ("/etc/drakey/config.toml", "../../x", "/x"),
            ("a/b.toml", "./methods/../methods", "a/methods"),
            ("/config.toml", "../x", "/x"),
        ];
        for (config, named, expected) in cases {
            let got = resolve_against(config, named);
            assert_eq!(
                got,
                std::path::PathBuf::from(expected),
                "{config} + {named}"
            );
        }
    }

    #[test]
    fn the_self_test_types_every_sample_word() {
        let (passed, total) = self_test();
        assert_eq!(passed, total);
        assert!(total >= 4);
    }

    #[test]
    fn percentiles_are_sane() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentile(&values, 0.0), 1.0);
        assert_eq!(percentile(&values, 1.0), 5.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }
}
