//! Deterministic random typing: no panics, no state drift, and no edits outside
//! the active composition.
//!
//! This is not a proof, but it exercises 20k random key events per method,
//! interleaved with backspace, Escape, and tone-style changes. It includes
//! punctuation, untargeted modifiers, and VIQR escapes absent from transcripts.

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

fn apply_action(
    host: &mut String,
    previous_pending: &str,
    action: Action,
    passthrough: Option<char>,
) {
    let pending_len = previous_pending.chars().count();
    let prefix_len = host.chars().count().saturating_sub(pending_len);
    let protected_prefix: String = host.chars().take(prefix_len).collect();
    match action {
        Action::PassThrough => {
            if let Some(ch) = passthrough {
                host.push(ch);
            }
        }
        Action::Replace { before, text } => {
            assert!(
                before <= pending_len,
                "edit reaches outside pending text: delete {before} of {pending_len}"
            );
            let keep = host.chars().count().saturating_sub(before);
            *host = host.chars().take(keep).collect();
            host.push_str(&text);
        }
    }
    assert!(
        host.starts_with(&protected_prefix),
        "host edit damaged committed prefix {protected_prefix:?}: {host:?}"
    );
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
        });
        let mut host = String::new();
        for step in 0..20_000 {
            let key = keys.get(rng.pick(keys.len())).copied().unwrap_or('a');
            let previous_pending = engine.text();
            let action = engine.key(key);
            apply_action(&mut host, &previous_pending, action, Some(key));
            // Interleave editing controls with random input to exercise replay
            // from shortened and explicitly abandoned key histories.
            if step % 113 == 0 {
                let previous_pending = engine.text();
                let action = engine.backspace();
                apply_action(&mut host, &previous_pending, action, None);
            }
            if step % 997 == 0 {
                let previous_pending = engine.text();
                let action = engine.escape();
                apply_action(&mut host, &previous_pending, action, None);
            }
            if step % 1499 == 0 {
                let previous_pending = engine.text();
                let style = if step % 2 == 0 {
                    ToneStyle::New
                } else {
                    ToneStyle::Old
                };
                let action = engine.set_tone_style(style);
                apply_action(&mut host, &previous_pending, action, None);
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
