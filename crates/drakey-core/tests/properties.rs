//! Property tests: invariants that must hold for *any* input, not just the
//! golden transcripts.

mod common;

use common::Host;
use drakey_core::{Method, ToneStyle};

/// Deterministic PRNG (xorshift64*), so failures are reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn pick(&mut self, alphabet: &[char]) -> char {
        let index = (self.next() % alphabet.len() as u64) as usize;
        alphabet.get(index).copied().unwrap_or('a')
    }
}

const KEYS: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'g', 'h', 'i', 'k', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v',
    'x', 'y', 'w', 'z', 'f', 'j', '1', '2', '5', '7', '9', '^', '\'', '`', '[', ']',
];

fn all_methods() -> [Method; 4] {
    [
        Method::Telex,
        Method::SimpleTelex,
        Method::Vni,
        Method::Viqr,
    ]
}

#[test]
fn random_input_never_panics_and_stays_deterministic() {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    for method in all_methods() {
        for _case in 0..500 {
            let len = 1 + (rng.next() % 24) as usize;
            let keys: String = (0..len).map(|_| rng.pick(KEYS)).collect();
            let mut first = Host::new(drakey_core::Options {
                method,
                ..Default::default()
            });
            let mut second = Host::new(drakey_core::Options {
                method,
                ..Default::default()
            });
            first.keys(&keys);
            second.keys(&keys);
            assert_eq!(
                first.buffer, second.buffer,
                "non-deterministic output for {keys:?} ({method:?})"
            );
        }
    }
}

#[test]
fn output_growth_is_bounded() {
    let mut rng = Rng(0xDEAD_BEEF_0000_0002);
    for method in all_methods() {
        for _case in 0..200 {
            let len = 1 + (rng.next() % 32) as usize;
            let keys: String = (0..len).map(|_| rng.pick(KEYS)).collect();
            let mut host = Host::new(drakey_core::Options {
                method,
                ..Default::default()
            });
            host.keys(&keys);
            // Every key can add at most three characters (a base letter plus a
            // tone/shape and, for `[`/`]`, one precomposed letter).
            assert!(
                host.buffer.chars().count() <= len * 2,
                "unbounded growth for {keys:?}: {:?}",
                host.buffer
            );
        }
    }
}

#[test]
fn backspacing_every_key_returns_to_empty() {
    let mut rng = Rng(0x1234_5678_9ABC_0003);
    for method in all_methods() {
        for _case in 0..200 {
            let len = 1 + (rng.next() % 12) as usize;
            let keys: String = (0..len)
                .map(|_| rng.pick(&['a', 'e', 'o', 'u', 'd', 'n', 'g', 'h', 'i', 't']))
                .collect();
            let mut host = Host::new(drakey_core::Options {
                method,
                ..Default::default()
            });
            host.keys(&keys);
            let typed = host.buffer.chars().count();
            for _ in 0..len {
                host.backspace();
            }
            assert_eq!(
                host.buffer, "",
                "backspace did not unwind {keys:?} ({method:?}), left {:?} from {typed} chars",
                host.buffer
            );
        }
    }
}

#[test]
fn tone_style_never_changes_words_without_the_special_pairs() {
    let words = ["vieejt", "nam", "tieengs", "banj", "chaof", "ddi", "hoc"];
    for keys in words {
        let mut old = Host::new(drakey_core::Options {
            method: Method::Telex,
            tone_style: ToneStyle::Old,
            ..Default::default()
        });
        let mut new = Host::new(drakey_core::Options {
            method: Method::Telex,
            tone_style: ToneStyle::New,
            ..Default::default()
        });
        old.keys(keys);
        new.keys(keys);
        assert_eq!(old.buffer, new.buffer, "style changed {keys:?}");
    }
}

#[test]
fn english_words_stay_unchanged_without_operators() {
    // No Telex operator letters (s f r x j z w) and no doubled vowels: the
    // engine must be a no-op, otherwise English typing is destroyed.
    let english = ["hello", "network", "table", "code", "input", "banana"];
    for word in english {
        let has_operator = word
            .chars()
            .any(|c| matches!(c, 's' | 'f' | 'r' | 'x' | 'j' | 'z' | 'w'));
        if has_operator {
            continue;
        }
        let mut host = Host::new(drakey_core::Options {
            method: Method::Telex,
            ..Default::default()
        });
        host.keys(word);
        assert_eq!(host.buffer, word, "English word {word} was transformed");
    }
}
