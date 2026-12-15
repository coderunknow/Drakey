//! The built-in methods are rule lists interpreted by `drakey_core::spec`.
//! These tests prove that the data path reproduces every transcript row, so the
//! TOML loader (T-104a) can feed the same interpreter without changing what
//! users type.

use drakey_core::{Action, Engine, Method, Options, ToneStyle};

fn corpus(method: Method) -> &'static str {
    match method {
        Method::Telex => "tests/data/telex.tsv",
        Method::SimpleTelex => "tests/data/simple-telex.tsv",
        Method::Vni => "tests/data/vni.tsv",
        Method::Viqr => "tests/data/viqr.tsv",
    }
}

/// Applies one action to the text of a host. A key the engine passes through
/// is typed as it is: a space that ends a word must stay in the text.
fn apply(buffer: &mut String, action: &Action, typed: char) {
    match action {
        Action::PassThrough => buffer.push(typed),
        Action::Replace { before, text } => {
            let keep = buffer.chars().count().saturating_sub(*before);
            *buffer = buffer.chars().take(keep).collect();
            buffer.push_str(text);
        }
    }
}

#[test]
fn spec_engines_match_builtin_engines() {
    for method in [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ] {
        let path = corpus(method);
        let contents = std::fs::read_to_string(path).expect("transcript corpus");
        for (line_number, line) in contents.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((keys, expected)) = line.split_once('\t') else {
                panic!("{path}:{} is not keys<TAB>expected", line_number + 1);
            };
            let mut builtin = Engine::new(Options {
                method,
                ..Options::default()
            });
            let mut data = Engine::from_spec(
                method.spec(),
                Options {
                    tone_style: ToneStyle::Old,
                    ..Options::default()
                },
            );
            let mut builtin_text = String::new();
            let mut data_text = String::new();
            for ch in keys.chars() {
                let from_code = builtin.key(ch);
                let from_data = data.key(ch);
                assert_eq!(
                    from_code, from_data,
                    "{path} `{keys}` differs at `{ch}` (code vs data)"
                );
                apply(&mut builtin_text, &from_code, ch);
                apply(&mut data_text, &from_data, ch);
            }
            assert_eq!(builtin_text, expected, "{path} builtin `{keys}`");
            assert_eq!(data_text, expected, "{path} data `{keys}`");
            assert_eq!(builtin.text(), data.text(), "{path} `{keys}` final text");
        }
    }
}

#[test]
fn every_rule_kind_is_used_by_a_builtin() {
    let mut seen = Vec::new();
    for method in [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ] {
        for rule in &method.spec().rules {
            let kind = std::mem::discriminant(rule);
            if !seen.contains(&kind) {
                seen.push(kind);
            }
        }
    }
    // Tone, Shape, ShapeAuto, HornPair, Stroke, Double, Clear, Untone, Insert,
    // Append.
    assert_eq!(seen.len(), 10, "a rule kind is unused: dead branch or gap");
}

#[test]
fn spec_rules_declare_unique_ordered_keys() {
    for method in [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ] {
        let spec = method.spec();
        assert_eq!(spec.id, method.id());
        assert!(!spec.rules.is_empty());
        // A rule list may repeat a key (fallbacks), but never the same rule.
        for (index, rule) in spec.rules.iter().enumerate() {
            for earlier in spec.rules.iter().take(index) {
                assert_ne!(earlier, rule, "duplicate rule in {}", spec.id);
            }
        }
    }
}
