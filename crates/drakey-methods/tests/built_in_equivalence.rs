//! The shipped method files describe the built-in methods exactly.
//!
//! `data/methods/*.toml` is the data form of the four built-in methods, so a
//! method can be shipped, reviewed and changed without touching the code.
//! These tests prove that the data and the code agree: the rule lists are
//! equal and every transcript row types the same.

use drakey_core::{Action, Engine, Method, Options, ToneStyle};
use drakey_methods::load;

/// The file that describes a built-in method.
fn method_file(method: Method) -> &'static str {
    match method {
        Method::Telex => "../../data/methods/telex.toml",
        Method::SimpleTelex => "../../data/methods/simple-telex.toml",
        Method::Vni => "../../data/methods/vni.toml",
        Method::Viqr => "../../data/methods/viqr.toml",
    }
}

/// The transcript corpus of a built-in method.
fn corpus(method: Method) -> &'static str {
    match method {
        Method::Telex => "../drakey-core/tests/data/telex.tsv",
        Method::SimpleTelex => "../drakey-core/tests/data/simple-telex.tsv",
        Method::Vni => "../drakey-core/tests/data/vni.tsv",
        Method::Viqr => "../drakey-core/tests/data/viqr.tsv",
    }
}

/// Applies one action to the text of a host. A key the engine passes through
/// is typed as it is: a space that ends a word must stay in the text.
fn apply(buffer: &mut String, action: Action, typed: char) {
    match action {
        Action::PassThrough => buffer.push(typed),
        Action::Replace { before, text } => {
            let keep = buffer.chars().count().saturating_sub(before);
            *buffer = buffer.chars().take(keep).collect();
            buffer.push_str(&text);
        }
    }
}

#[test]
fn every_built_in_method_has_a_file_that_describes_it() {
    for method in Method::ALL {
        let path = method_file(method);
        let text = std::fs::read_to_string(path).expect("method file");
        let file = load(&text).expect("method");
        assert_eq!(file.id, method.id());
        assert_eq!(
            file.spec,
            method.spec().clone(),
            "{path} does not describe {}",
            method.id()
        );
        assert!(file.warnings.is_empty(), "{path}: {:?}", file.warnings);
    }
}

#[test]
fn a_loaded_method_types_every_transcript_like_the_built_in_one() {
    for method in Method::ALL {
        let text = std::fs::read_to_string(method_file(method)).expect("method file");
        let file = load(&text).expect("method");
        let path = corpus(method);
        let corpus = std::fs::read_to_string(path).expect("transcript corpus");
        for (number, line) in corpus.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((keys, expected)) = line.split_once('\t') else {
                panic!("{path}:{} is not keys<TAB>expected", number + 1);
            };
            let mut builtin = Engine::new(Options {
                method,
                ..Options::default()
            });
            let mut data = Engine::from_spec(
                file.spec(),
                Options {
                    tone_style: ToneStyle::Old,
                    ..Options::default()
                },
            );
            let mut builtin_text = String::new();
            let mut data_text = String::new();
            for ch in keys.chars() {
                apply(&mut builtin_text, builtin.key(ch), ch);
                apply(&mut data_text, data.key(ch), ch);
            }
            assert_eq!(builtin_text, expected, "{path} builtin `{keys}`");
            assert_eq!(data_text, expected, "{path} data `{keys}`");
        }
    }
}
