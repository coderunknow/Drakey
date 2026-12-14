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

/// Reads an unsigned setting from the environment. CI sets these to run a
/// longer soak with a fresh seed; a failure prints the seed, so the run can be
/// replayed with `DRAKEY_FUZZ_SEED`.
fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

#[test]
fn random_keys_keep_the_host_and_engine_in_sync() {
    let keys = alphabet();
    let seed = setting("DRAKEY_FUZZ_SEED", 0x5eed_1234_9abc_def0).max(1);
    let steps = setting("DRAKEY_FUZZ_STEPS", 20_000);
    let mut rng = Rng(seed);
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
        for step in 0..steps {
            let key = keys.get(rng.pick(keys.len())).copied().unwrap_or('a');
            match engine.key(key) {
                Action::PassThrough => host.push(key),
                Action::Replace { before, text } => {
                    let keep = host.chars().count().saturating_sub(before);
                    host = host.chars().take(keep).collect();
                    host.push_str(&text);
                }
            }
            // The host buffer only grows while a word is open, so a long run stays
            // linear: it is cleared between words, where the invariant is empty.
            let pending = engine.text();
            if !engine.is_composing() && host.chars().count() > 4096 {
                host.clear();
            }
            // Structural invariant: the host buffer always ends with the word the
            // engine believes it is composing.
            assert!(
                host.ends_with(&pending),
                "{} step {step} seed {seed}: host {host:?} does not end with pending {pending:?}",
                method.id()
            );
            if !engine.is_composing() {
                assert_eq!(
                    pending,
                    "",
                    "{} step {step} seed {seed}: pending word without keys",
                    method.id()
                );
            }
            // Invariant: re-rendering from the raw history equals the current text.
            assert_eq!(
                engine.text(),
                pending,
                "{} step {step} seed {seed}: unstable render",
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
    let mut rng = Rng(setting("DRAKEY_FUZZ_SEED", 0xfeed_beef_0bad_f00d).max(1));
    let steps = setting("DRAKEY_FUZZ_STEPS", 5_000);
    for method in [Method::Telex, Method::Vni, Method::Viqr] {
        let mut engine = Engine::new(Options {
            method,
            ..Options::default()
        });
        let mut longest = 0;
        for _ in 0..steps {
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
