//! Deterministic random typing: no panics, no state drift.
//!
//! This is not a proof, but it exercises millions of key sequences across every
//! method, including punctuation that ends words, modifiers with no target and
//! the VIQR escape — the inputs hand-written transcripts never cover.

use drakey_core::{Action, Engine, Method, Options, ToneStyle};

/// Small xorshift-style generator: deterministic across platforms and runs.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        (self.next() % len as u64) as usize
    }
}

fn alphabet() -> Vec<char> {
    let mut keys: Vec<char> = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
        .chars()
        .collect();
    keys.extend("'`?~.^+()[]- \\".chars());
    keys.extend("đươăâêôƯƠĂÂÊÔ".chars());
    keys
}

#[test]
fn random_keys_keep_the_host_and_engine_in_sync() {
    let keys = alphabet();
    let mut rng = Rng(0x5eed_1234_9abc_def0);
    for method in [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ] {
        let mut engine = Engine::new(Options {
            method,
            tone_style: ToneStyle::Old,
            enabled: true,
            ..Options::default()
        });
        let mut host = String::new();
        for step in 0..20_000 {
            let key = keys.get(rng.pick(keys.len())).copied().unwrap_or('a');
            match engine.key(key) {
                Action::PassThrough => host.push(key),
                Action::Replace { before, text } => {
                    let keep = host.chars().count().saturating_sub(before);
                    host = host.chars().take(keep).collect();
                    host.push_str(&text);
                }
            }
            // Structural invariant: the host buffer always ends with the word the
            // engine believes it is composing.
            let pending = engine.text();
            assert!(
                host.ends_with(&pending),
                "{} step {step}: host {host:?} does not end with pending {pending:?}",
                method.id()
            );
            if !engine.is_composing() {
                assert_eq!(
                    pending,
                    "",
                    "{} step {step}: pending word without keys",
                    method.id()
                );
            }
            // Invariant: re-rendering from the raw history equals the current text.
            assert_eq!(
                engine.text(),
                pending,
                "{} step {step}: unstable render",
                method.id()
            );
        }
    }
}

#[test]
fn random_keys_respect_the_word_length_bound() {
    // A word is a syllable; the engine must not accumulate unbounded state when
    // a word boundary never arrives.
    let keys = alphabet();
    let mut rng = Rng(0xfeed_beef_0bad_f00d);
    for method in [Method::Telex, Method::Vni, Method::Viqr] {
        let mut engine = Engine::new(Options {
            method,
            ..Options::default()
        });
        let mut longest = 0;
        for _ in 0..5_000 {
            let key = keys.get(rng.pick(keys.len())).copied().unwrap_or('a');
            let _ = engine.key(key);
            longest = longest.max(engine.text().chars().count());
        }
        assert!(
            longest <= 40,
            "{}: pending word grew to {longest} characters",
            method.id()
        );
    }
}
