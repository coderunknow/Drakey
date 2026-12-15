//! Golden transcripts: every line is `keys<TAB>expected`.
//!
//! These are the regression gate for the engine. Adding a method or changing a
//! rule requires a new row here (see `docs/planning/15-test-benchmark.md`).

mod common;

use common::Host;
use drakey_core::{Method, Options};

/// Replays every row and returns how many were checked and what went wrong.
///
/// A problem is a malformed row or a row whose text differs from its expected
/// text. The rows are collected rather than asserted one by one, so the
/// negative test below can check that a bad row is reported.
fn replay(name: &str, data: &str, method: Method) -> (usize, Vec<String>) {
    let mut checked = 0usize;
    let mut problems = Vec::new();
    for (index, raw_line) in data.lines().enumerate() {
        let line = raw_line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        let Some(keys) = fields.next() else { continue };
        let Some(expected) = fields.next() else {
            problems.push(format!("{name}:{}: missing expected column", index + 1));
            continue;
        };
        let mut host = Host::new(Options {
            method,
            ..Options::default()
        });
        host.keys(keys);
        if host.buffer != expected {
            problems.push(format!(
                "{name}:{}: keys={keys:?} expected={expected:?} got={:?}",
                index + 1,
                host.buffer
            ));
        }
        checked += 1;
    }
    (checked, problems)
}

fn run(name: &str, data: &str, method: Method) {
    let (checked, problems) = replay(name, data, method);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(checked >= 10, "{name}: too few transcript rows ({checked})");
}

#[test]
fn a_known_bad_expectation_is_reported() {
    // Negative test for the golden gate: the harness must fail on a wrong row,
    // or a passing run would prove nothing.
    let data = "aa\tâ\nas\tá\naa\tXX\n";
    let (checked, problems) = replay("negative", data, Method::Telex);
    assert_eq!(checked, 3);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        matches!(problems.as_slice(), [only] if only.contains("negative:3")),
        "{problems:?}"
    );
}

#[test]
fn a_malformed_row_is_reported() {
    let (_, problems) = replay("malformed", "aa\n", Method::Telex);
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn telex_transcripts() {
    run("telex", include_str!("data/telex.tsv"), Method::Telex);
}

#[test]
fn simple_telex_transcripts() {
    run(
        "simple-telex",
        include_str!("data/simple-telex.tsv"),
        Method::SimpleTelex,
    );
}

#[test]
fn vni_transcripts() {
    run("vni", include_str!("data/vni.tsv"), Method::Vni);
}

#[test]
fn viqr_transcripts() {
    run("viqr", include_str!("data/viqr.tsv"), Method::Viqr);
}

#[test]
fn tone_style_changes_only_open_oa_oe_uy() {
    // The two conventions differ only for open syllables with oa/oe/uy.
    let pairs = [
        ("hoaf", "hòa", "hoà"),
        ("khoer", "khỏe", "khoẻ"),
        ("thuyr", "thủy", "thuỷ"),
    ];
    for (keys, old, new) in pairs {
        let mut a = Host::new(Options {
            method: Method::Telex,
            ..Options::default()
        });
        a.keys(keys);
        assert_eq!(a.buffer, old);
        let mut b = Host::new(Options {
            method: Method::Telex,
            tone_style: drakey_core::ToneStyle::New,
            ..Options::default()
        });
        b.keys(keys);
        assert_eq!(b.buffer, new);
    }
}
