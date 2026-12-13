//! `drakey` command line: type, check, replay, benchmark and validate.
//!
//! Used by CI and by contributors as the fastest feedback loop; the engine is
//! identical to the one the OS adapters call.

mod json;

use std::process::ExitCode;
use std::time::Instant;

use drakey_core::{Action, Engine, Method, Options, ToneStyle};

const USAGE: &str = "\
drakey — Vietnamese input engine tools

USAGE:
  drakey type [--method M] [--tone-style S] [--json] <keys>
  drakey check [--json] <transcript.tsv>...
  drakey replay <transcript.jsonl> [--method M] [--tone-style S]
  drakey bench [--method M] [--iters N] [--max-p99-us US] [--json]
  drakey validate <word>
  drakey methods
  drakey --version | --help

METHODS: telex, simple-telex, vni, viqr
STYLES:  old, new

TSV format:    keys<TAB>expected        (one word per line, `#` comment)
JSONL format:  {\"seq\":1,\"key\":{\"ch\":\"v\"},\"expect\":{...}}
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
        "check" => cmd_check(rest),
        "replay" => cmd_replay(rest),
        "bench" => cmd_bench(rest),
        "validate" => cmd_validate(rest),
        "methods" => cmd_methods(rest),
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

fn set_method(options: &mut Options, value: &str) -> Result<(), String> {
    options.method = Method::parse(value).ok_or_else(|| format!("unknown method {value:?}"))?;
    Ok(())
}

fn set_style(options: &mut Options, value: &str) -> Result<(), String> {
    options.tone_style = match value {
        "new" => ToneStyle::New,
        "old" => ToneStyle::Old,
        _ => return Err(format!("unknown tone style {value:?}")),
    };
    Ok(())
}

fn parse_options(args: &[String]) -> Result<(Options, Vec<String>), String> {
    let mut options = Options::default();
    let mut positional = Vec::new();
    let mut method_seen = false;
    let mut style_seen = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if arg == "--" {
            positional.extend(args.iter().skip(index + 1).cloned());
            break;
        } else if let Some(value) = arg.strip_prefix("--method=") {
            if method_seen {
                return Err("duplicate option --method".to_string());
            }
            set_method(&mut options, value)?;
            method_seen = true;
            index += 1;
        } else if arg == "--method" {
            if method_seen {
                return Err("duplicate option --method".to_string());
            }
            let value = args
                .get(index + 1)
                .ok_or_else(|| "missing value for --method".to_string())?;
            set_method(&mut options, value)?;
            method_seen = true;
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--tone-style=") {
            if style_seen {
                return Err("duplicate option --tone-style".to_string());
            }
            set_style(&mut options, value)?;
            style_seen = true;
            index += 1;
        } else if arg == "--tone-style" {
            if style_seen {
                return Err("duplicate option --tone-style".to_string());
            }
            let value = args
                .get(index + 1)
                .ok_or_else(|| "missing value for --tone-style".to_string())?;
            set_style(&mut options, value)?;
            style_seen = true;
            index += 2;
        } else if arg.starts_with('-') {
            return Err(format!(
                "unknown option {arg:?}; use `--` before literal arguments"
            ));
        } else {
            positional.push(arg.to_string());
            index += 1;
        }
    }
    Ok((options, positional))
}

fn extract_flag(args: &[String], flag: &str) -> (bool, Vec<String>) {
    let mut found = false;
    let mut after_separator = false;
    let mut remaining = Vec::new();
    for arg in args {
        if arg == "--" {
            after_separator = true;
            remaining.push(arg.clone());
        } else if !after_separator && arg == flag {
            found = true;
        } else {
            remaining.push(arg.clone());
        }
    }
    (found, remaining)
}

fn methods_json() -> String {
    let entries = [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ]
    .iter()
    .map(|method| format!("\"{}\"", json::escape(method.id())))
    .collect::<Vec<_>>()
    .join(",");
    format!("[{entries}]")
}

fn cmd_methods(args: &[String]) -> ExitCode {
    let methods = [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ];
    match args {
        [] => {
            for method in methods {
                println!("{}", method.id());
            }
            ExitCode::SUCCESS
        }
        [flag] if flag == "--json" => {
            println!("{}", methods_json());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: drakey methods [--json]");
            ExitCode::FAILURE
        }
    }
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

fn cmd_type(args: &[String]) -> ExitCode {
    let (wants_json, filtered) = extract_flag(args, "--json");
    let (options, positional) = match parse_options(&filtered) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let keys = positional.join(" ");
    let mut engine = Engine::new(options);
    if wants_json {
        // NDJSON: one line per key, for adapter debugging and diffing.
        for ch in keys.chars() {
            let action = engine.key(ch);
            let (kind, before, text) = match &action {
                Action::PassThrough => ("pass", 0, String::new()),
                Action::Replace { before, text } => ("replace", *before, text.clone()),
            };
            println!(
                "{{\"key\":\"{}\",\"action\":\"{kind}\",\"before\":{before},\"text\":\"{}\",\"word\":\"{}\"}}",
                json::escape(&ch.to_string()),
                json::escape(&text),
                json::escape(&engine.text())
            );
        }
        return ExitCode::SUCCESS;
    }
    println!("{}", type_into(&mut engine, &keys));
    ExitCode::SUCCESS
}

fn check_json(checked: usize, failures: usize) -> String {
    format!("{{\"checked\":{checked},\"failures\":{failures}}}")
}

fn parse_tsv_row(line: &str) -> Result<Option<(&str, &str)>, &'static str> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.trim().is_empty() || line.trim_start().starts_with('#') {
        return Ok(None);
    }
    let mut fields = line.split('\t');
    let keys = fields.next().unwrap_or_default();
    let expected = fields.next().ok_or("missing expected column")?;
    if fields.next().is_some() {
        return Err("unexpected extra TSV column");
    }
    Ok(Some((keys, expected)))
}

fn cmd_check(args: &[String]) -> ExitCode {
    let (wants_json, filtered) = extract_flag(args, "--json");
    let (options, positional) = match parse_options(&filtered) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if positional.is_empty() {
        eprintln!("usage: drakey check <transcript.tsv>...");
        return ExitCode::FAILURE;
    }
    let mut total_checked = 0usize;
    let mut total_failures = 0usize;
    for path in &positional {
        let data = match std::fs::read_to_string(path) {
            Ok(data) => data,
            Err(err) => {
                eprintln!("error: cannot read {path}: {err}");
                total_failures += 1;
                continue;
            }
        };
        for (line_no, raw) in data.lines().enumerate() {
            let (keys, expected) = match parse_tsv_row(raw) {
                Ok(Some(row)) => row,
                Ok(None) => continue,
                Err(error) => {
                    eprintln!("{path}:{}: {error}", line_no + 1);
                    total_failures += 1;
                    continue;
                }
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
    if wants_json {
        println!("{}", check_json(total_checked, total_failures));
    }
    if total_failures == 0 {
        if !wants_json {
            println!("ok: {total_checked} transcripts");
        }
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
    let Some(raw_items) = value.get("effects") else {
        return Ok(None);
    };
    let Some(items) = raw_items.as_array() else {
        return Err("expect.effects must be an array".to_string());
    };
    let mut effects = Vec::new();
    for item in items {
        let kind = item
            .get("t")
            .and_then(json::Json::as_str)
            .ok_or_else(|| "each expect.effects item needs a string `t`".to_string())?
            .to_string();
        let deleted = match item.get("del") {
            None => 0,
            Some(value) => {
                let count = value
                    .as_u64()
                    .ok_or_else(|| "effect `del` must be a non-negative integer".to_string())?;
                usize::try_from(count)
                    .map_err(|_| "effect `del` exceeds this platform's usize".to_string())?
            }
        };
        let text = match item.get("text") {
            None => String::new(),
            Some(value) => value
                .as_str()
                .ok_or_else(|| "effect `text` must be a string".to_string())?
                .to_string(),
        };
        effects.push((kind, deleted, text));
    }
    Ok(Some(effects))
}

fn cmd_replay(args: &[String]) -> ExitCode {
    let (options, positional) = match parse_options(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if positional.len() != 1 {
        eprintln!("usage: drakey replay <transcript.jsonl>");
        return ExitCode::FAILURE;
    }
    let path = positional.first().map(String::as_str).unwrap_or_default();
    let data = match std::fs::read_to_string(path) {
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
        let ch_text = document
            .get("key")
            .and_then(|key| key.get("ch"))
            .and_then(json::Json::as_str);
        let Some(ch_text) = ch_text else {
            eprintln!("{path}:{position}: missing key.ch string");
            failures += 1;
            continue;
        };
        let mut characters = ch_text.chars();
        let Some(ch) = characters.next() else {
            eprintln!("{path}:{position}: key.ch must contain exactly one character");
            failures += 1;
            continue;
        };
        if characters.next().is_some() {
            eprintln!("{path}:{position}: key.ch must contain exactly one character");
            failures += 1;
            continue;
        }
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
        let consumed = match expect.get("consumed") {
            None => None,
            Some(value) => match value.as_bool() {
                Some(consumed) => Some(consumed),
                None => {
                    eprintln!("{path}:{position}: expect.consumed must be a boolean");
                    failures += 1;
                    continue;
                }
            },
        };
        let expected_text = match expect.get("text") {
            None => None,
            Some(value) => match value.as_str() {
                Some(text) => Some(text.to_string()),
                None => {
                    eprintln!("{path}:{position}: expect.text must be a string");
                    failures += 1;
                    continue;
                }
            },
        };
        let expected = match expected_effects(expect) {
            Ok(expected) => expected,
            Err(error) => {
                eprintln!("{path}:{position}: {error}");
                failures += 1;
                continue;
            }
        };
        if consumed.is_none() && expected_text.is_none() && expected.is_none() {
            eprintln!("{path}:{position}: expect has no assertions");
            failures += 1;
            continue;
        }

        let action = engine.key(ch);
        let actual = describe(&action);
        checked += 1;
        if let Some(consumed) = consumed {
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
        if let Some(expected) = expected {
            if expected != actual {
                eprintln!(
                    "{path}:{position}: key {ch:?} effects {actual:?}, expected {expected:?}"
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

const DEFAULT_BENCH_ITERS: usize = 20_000;
const MAX_BENCH_ITERS: usize = 100_000;

fn parse_bench_iterations(value: &str) -> Result<usize, &'static str> {
    match value.parse::<usize>() {
        Ok(parsed) if (1..=MAX_BENCH_ITERS).contains(&parsed) => Ok(parsed),
        _ => Err("benchmark iteration count is out of range"),
    }
}

fn cmd_bench(args: &[String]) -> ExitCode {
    const DEFAULT_ITERS: usize = DEFAULT_BENCH_ITERS;
    const MAX_ITERS: usize = MAX_BENCH_ITERS;

    // Bound the per-key sample allocation and reject invalid values instead of
    // silently falling back to a different benchmark configuration.
    let mut limit: Option<f64> = None;
    let mut requested_iters: Option<usize> = None;
    let mut as_json = false;
    let mut filtered: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args.get(index).map(String::as_str).unwrap_or_default();
        if arg == "--max-p99-us" || arg == "--iters" {
            if (arg == "--max-p99-us" && limit.is_some())
                || (arg == "--iters" && requested_iters.is_some())
            {
                eprintln!("error: duplicate option {arg}");
                return ExitCode::FAILURE;
            }
            let value = args
                .get(index + 1)
                .ok_or_else(|| format!("missing value for {arg}"));
            let value = match value {
                Ok(value) => value,
                Err(error) => {
                    eprintln!("error: {error}");
                    return ExitCode::FAILURE;
                }
            };
            if arg == "--max-p99-us" {
                match value.parse::<f64>() {
                    Ok(parsed) if parsed.is_finite() && parsed >= 0.0 => limit = Some(parsed),
                    _ => {
                        eprintln!("error: invalid p99 budget {value:?}");
                        return ExitCode::FAILURE;
                    }
                }
            } else {
                match parse_bench_iterations(value) {
                    Ok(parsed) => requested_iters = Some(parsed),
                    Err(_) => {
                        eprintln!("error: --iters must be between 1 and {MAX_ITERS}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--max-p99-us=") {
            if limit.is_some() {
                eprintln!("error: duplicate option --max-p99-us");
                return ExitCode::FAILURE;
            }
            match value.parse::<f64>() {
                Ok(parsed) if parsed.is_finite() && parsed >= 0.0 => limit = Some(parsed),
                _ => {
                    eprintln!("error: invalid p99 budget {value:?}");
                    return ExitCode::FAILURE;
                }
            }
            index += 1;
        } else if let Some(value) = arg.strip_prefix("--iters=") {
            if requested_iters.is_some() {
                eprintln!("error: duplicate option --iters");
                return ExitCode::FAILURE;
            }
            match parse_bench_iterations(value) {
                Ok(parsed) => requested_iters = Some(parsed),
                Err(_) => {
                    eprintln!("error: --iters must be between 1 and {MAX_ITERS}");
                    return ExitCode::FAILURE;
                }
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
    let positional_iters = match positional.as_slice() {
        [] => None,
        [value] => match value.parse::<usize>() {
            Ok(parsed) if (1..=MAX_ITERS).contains(&parsed) => Some(parsed),
            _ => {
                eprintln!("error: unexpected argument or invalid iteration count {value:?}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("error: unexpected benchmark arguments: {positional:?}");
            return ExitCode::FAILURE;
        }
    };
    if requested_iters.is_some() && positional_iters.is_some() {
        eprintln!("error: specify benchmark iterations only once");
        return ExitCode::FAILURE;
    }
    let iters = requested_iters
        .or(positional_iters)
        .unwrap_or(DEFAULT_ITERS);
    let corpus = "vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf";
    let mut samples: Vec<f64> = Vec::with_capacity(iters * corpus.chars().count());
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
    let keys = samples.len();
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

fn cmd_validate(args: &[String]) -> ExitCode {
    let Some(word) = args.first() else {
        eprintln!("usage: drakey validate <word>");
        return ExitCode::FAILURE;
    };
    let valid = drakey_core::Word::parse(word).is_valid_syllable();
    println!("{word}: {}", if valid { "valid" } else { "invalid" });
    if valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::{
        bench_json, check_json, describe, expected_effects, extract_flag, methods_json,
        parse_bench_iterations, parse_options, parse_tsv_row, percentile, type_into,
    };
    use drakey_core::{Action, Engine, Options};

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
    fn bench_json_is_one_stable_line() {
        let line = bench_json("telex", 100, 1.5, [1.0, 2.0, 3.0, 4.0], 42);
        assert!(line.starts_with("{\"method\":\"telex\""));
        assert!(line.contains("\"p99_us\":3.000"));
        assert!(line.contains("\"checksum\":42"));
        assert!(!line.contains('\n'));
    }

    #[test]
    fn cli_json_summaries_are_stable() {
        assert_eq!(
            methods_json(),
            "[\"telex\",\"simple-telex\",\"vni\",\"viqr\"]"
        );
        assert_eq!(check_json(12, 0), "{\"checked\":12,\"failures\":0}");
    }

    #[test]
    fn option_errors_are_not_silently_defaulted() {
        assert!(parse_options(&["--method".to_string()]).is_err());
        assert!(parse_options(&["--method".to_string(), "nope".to_string()]).is_err());
        assert!(parse_options(&["--tone-style=legacy".to_string()]).is_err());
        assert!(parse_options(&["--bogus".to_string()]).is_err());
        assert!(
            parse_options(&["--method=telex".to_string(), "--method=vni".to_string(),]).is_err()
        );
    }

    #[test]
    fn separator_allows_literal_dash_prefixed_input() {
        let parsed = parse_options(&["--".to_string(), "--not-an-option".to_string()]);
        assert_eq!(
            parsed.map(|(_, positional)| positional),
            Ok(vec!["--not-an-option".to_string()])
        );
    }

    #[test]
    fn json_flag_after_separator_stays_literal() {
        let args = ["--json".to_string(), "--".to_string(), "--json".to_string()];
        let (enabled, remaining) = extract_flag(&args, "--json");
        assert!(enabled);
        assert_eq!(remaining, vec!["--".to_string(), "--json".to_string()]);
    }

    #[test]
    fn replay_distinguishes_empty_effects_from_missing_expectations() {
        let empty = super::json::parse("{\"effects\":[]}").expect("valid JSON");
        assert_eq!(expected_effects(&empty), Ok(Some(Vec::new())));
        let malformed = super::json::parse("{\"effects\":false}").expect("valid JSON");
        assert!(expected_effects(&malformed).is_err());
    }

    #[test]
    fn checker_rejects_empty_and_whitespace_extra_tsv_columns() {
        assert_eq!(parse_tsv_row("a\ta\t"), Err("unexpected extra TSV column"));
        assert_eq!(parse_tsv_row("b\tb\t "), Err("unexpected extra TSV column"));
        assert_eq!(parse_tsv_row("ok\tok"), Ok(Some(("ok", "ok"))));
    }

    #[test]
    fn bench_rejects_unsafe_iteration_counts() {
        assert!(parse_bench_iterations("0").is_err());
        assert!(parse_bench_iterations("100001").is_err());
        assert_eq!(parse_bench_iterations("20000"), Ok(20_000));
    }

    #[test]
    fn percentiles_are_sane() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentile(&values, 0.0), 1.0);
        assert_eq!(percentile(&values, 1.0), 5.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }
}
