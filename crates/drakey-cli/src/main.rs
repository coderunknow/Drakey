//! `drakey` command line: type, replay, benchmark and validate.
//!
//! Used by CI and by contributors as the fastest feedback loop; the engine is
//! identical to the one the OS adapters call.

use std::process::ExitCode;
use std::time::Instant;

use drakey_core::{Action, Engine, Method, Options, ToneStyle};

const USAGE: &str = "\
drakey — Vietnamese input engine tools

USAGE:
  drakey type [--method M] [--tone-style S] <keys>
  drakey check <transcript.tsv> [--method M]
  drakey bench [--method M] [--iters N]
  drakey validate <word>
  drakey methods

METHODS: telex, simple-telex, vni, viqr
STYLES:  old, new

Transcript format: one `keys<TAB>expected` per line; `#` starts a comment.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match args.first() {
        Some(c) => c.as_str(),
        None => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
    };
    let rest = args.get(1..).unwrap_or(&[]);
    match command {
        "type" => cmd_type(rest),
        "check" => cmd_check(rest),
        "bench" => cmd_bench(rest),
        "validate" => cmd_validate(rest),
        "methods" => {
            for method in [
                Method::Telex,
                Method::SimpleTelex,
                Method::Vni,
                Method::Viqr,
            ] {
                println!("{}", method.id());
            }
            ExitCode::SUCCESS
        }
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn set_method(options: &mut Options, value: &str) {
    match Method::parse(value) {
        Some(method) => options.method = method,
        None => eprintln!("warning: unknown method {value:?}, keeping default"),
    }
}

fn set_style(options: &mut Options, value: &str) {
    match value {
        "new" => options.tone_style = ToneStyle::New,
        "old" => options.tone_style = ToneStyle::Old,
        _ => eprintln!("warning: unknown tone style {value:?}, keeping default"),
    }
}

fn parse_options(args: &[String]) -> (Options, Vec<String>) {
    let mut options = Options::default();
    let mut positional = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if let Some(value) = arg.strip_prefix("--method=") {
            set_method(&mut options, value);
            index += 1;
        } else if arg == "--method" {
            match args.get(index + 1) {
                Some(value) => {
                    set_method(&mut options, value);
                    index += 2;
                }
                None => index += 1,
            }
        } else if let Some(value) = arg.strip_prefix("--tone-style=") {
            set_style(&mut options, value);
            index += 1;
        } else if arg == "--tone-style" {
            match args.get(index + 1) {
                Some(value) => {
                    set_style(&mut options, value);
                    index += 2;
                }
                None => index += 1,
            }
        } else {
            positional.push(arg.to_string());
            index += 1;
        }
    }
    (options, positional)
}

fn type_into(engine: &mut Engine, keys: &str) -> String {
    let mut buffer = String::new();
    for ch in keys.chars() {
        match engine.key(ch) {
            Action::PassThrough => buffer.push(ch),
            Action::Replace { before, text } => {
                let keep = buffer.chars().count().saturating_sub(before);
                buffer = buffer.chars().take(keep).collect();
                buffer.push_str(&text);
            }
        }
    }
    buffer
}

fn cmd_type(args: &[String]) -> ExitCode {
    let (options, positional) = parse_options(args);
    let keys = positional.join(" ");
    let mut engine = Engine::new(options);
    let text = type_into(&mut engine, &keys);
    println!("{text}");
    ExitCode::SUCCESS
}

fn cmd_check(args: &[String]) -> ExitCode {
    let (options, positional) = parse_options(args);
    let Some(path) = positional.first() else {
        eprintln!("usage: drakey check <transcript.tsv> [--method M]");
        return ExitCode::FAILURE;
    };
    let data = match std::fs::read_to_string(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("error: cannot read {path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut failures = 0usize;
    let mut checked = 0usize;
    for (line_no, raw) in data.lines().enumerate() {
        let line = raw.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        let keys = fields.next().unwrap_or_default();
        let expected = fields.next();
        let Some(expected) = expected else {
            eprintln!("{path}:{}: missing expected column", line_no + 1);
            failures += 1;
            continue;
        };
        let mut engine = Engine::new(options);
        let actual = type_into(&mut engine, keys);
        checked += 1;
        if actual != expected {
            eprintln!(
                "{path}:{}: {keys:?} => {actual:?}, expected {expected:?}",
                line_no + 1
            );
            failures += 1;
        }
    }
    if failures == 0 {
        println!("ok: {checked} transcripts");
        ExitCode::SUCCESS
    } else {
        eprintln!("{failures} of {checked} transcripts failed");
        ExitCode::FAILURE
    }
}

fn cmd_bench(args: &[String]) -> ExitCode {
    let (options, positional) = parse_options(args);
    let iters: usize = positional
        .first()
        .and_then(|s| s.parse().ok())
        .unwrap_or(50_000);
    let corpus = "vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf";
    let start = Instant::now();
    let mut checksum = 0usize;
    for _ in 0..iters {
        let mut engine = Engine::new(options);
        for ch in corpus.chars() {
            if let Action::Replace { text, .. } = engine.key(ch) {
                checksum = checksum.wrapping_add(text.len());
            }
        }
    }
    let elapsed = start.elapsed();
    let keys = iters.saturating_mul(corpus.chars().count());
    let per_key = elapsed.as_secs_f64() / keys.max(1) as f64;
    println!("keys: {keys}");
    println!("total: {:.3} ms", elapsed.as_secs_f64() * 1000.0);
    println!("per key: {:.3} us", per_key * 1_000_000.0);
    println!("keys/s: {:.0}", 1.0 / per_key.max(f64::MIN_POSITIVE));
    println!("checksum: {checksum}");
    ExitCode::SUCCESS
}

fn cmd_validate(args: &[String]) -> ExitCode {
    let Some(word) = args.first() else {
        eprintln!("usage: drakey validate <word>");
        return ExitCode::FAILURE;
    };
    let valid = parse_word(word).is_valid_syllable();
    println!("{word}: {}", if valid { "valid" } else { "invalid" });
    if valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Split a precomposed Vietnamese string into the engine's letter model.
fn parse_word(text: &str) -> drakey_core::Word {
    let mut word = drakey_core::Word::new();
    let mut tone = drakey_core::Tone::None;
    for ch in text.chars() {
        match drakey_core::decompose(ch) {
            Some((base, shape, t)) => {
                if t != drakey_core::Tone::None {
                    tone = t;
                }
                word.push_shaped(base, shape);
            }
            None => word.push(ch.to_ascii_lowercase()),
        }
    }
    word.set_tone(tone);
    word
}
