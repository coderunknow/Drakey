//! Golden transcripts: every line is `keys<TAB>expected`.
//!
//! These are the regression gate for the engine. Adding a method or changing a
//! rule requires a new row here (see `docs/planning/15-test-benchmark.md`).

mod common;

use common::Host;
use drakey_core::{Method, Options};

fn run(name: &str, data: &str, method: Method) {
    let mut checked = 0usize;
    let mut malformed = 0usize;
    for (index, raw_line) in data.lines().enumerate() {
        let line = raw_line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        let Some(keys) = fields.next() else { continue };
        let Some(expected) = fields.next() else {
            eprintln!("{name}:{}: missing expected column", index + 1);
            malformed += 1;
            continue;
        };
        let mut host = Host::new(Options {
            method,
            ..Options::default()
        });
        host.keys(keys);
        assert_eq!(host.buffer, expected, "{name}:{}: keys={keys:?}", index + 1);
        checked += 1;
    }
    assert_eq!(malformed, 0, "{name}: malformed rows");
    assert!(checked >= 10, "{name}: too few transcript rows ({checked})");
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
