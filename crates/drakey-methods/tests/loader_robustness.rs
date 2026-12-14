//! The method loader never panics on any file: a method file comes from the user, so a malformed
//! one must end in an error. A method the loader accepts must also build an engine that types.
//!
//! The generator is seeded and dependency-free, so a failure replays from its seed.

use drakey_core::{Engine, Options};
use drakey_methods::load;

/// A xorshift generator: small, deterministic, no external crate.
struct Rng(u64);

impl Rng {
    fn step(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick(&mut self, items: &[&'static str]) -> &'static str {
        let index = usize::try_from(self.step() % items.len() as u64).unwrap_or(0);
        items.get(index).copied().unwrap_or("")
    }
}

/// Pieces that real method files are made of, plus the ones that break them.
const FRAGMENTS: &[&str] = &[
    "schema = 1\n",
    "schema = 2\n",
    "id = \"x\"\n",
    "name = \"X\"\n",
    "escape_char = \"\\\\\"\n",
    "repeat_cancels = false\n",
    "[[rule]]\n",
    "key = \"s\"\n",
    "key = \"S\"\n",
    "key = \"ss\"\n",
    "key = \"\"\n",
    "kind = \"tone\"\n",
    "kind = \"shape\"\n",
    "kind = \"double\"\n",
    "kind = \"insert\"\n",
    "kind = \"append\"\n",
    "kind = \"stroke\"\n",
    "kind = \"horn_pair\"\n",
    "kind = \"remove_all\"\n",
    "kind = \"nope\"\n",
    "tone = \"acute\"\n",
    "tone = \"dot\"\n",
    "tone = \"none\"\n",
    "shape = \"auto\"\n",
    "shape = \"circumflex\"\n",
    "shape = \"breve\"\n",
    "text = \"đ\"\n",
    "text = \"ab\"\n",
    "priority = 9223372036854775807\n",
    "priority = -3\n",
    "when = { has_vowel = true }\n",
    "when = { has_vowel = \"yes\" }\n",
    "when = { no_letters = false }\n",
    "when = { position = \"end\" }\n",
    "when = { position = \"middle\" }\n",
    "when = { tone_absent = true }\n",
    "when = { shape_absent_for = true }\n",
    "when = { rime_in = [\"uo\", \"\"] }\n",
    "when = { preceded_by = [\"d\"] }\n",
    "when = { last_vowel_in = [\"a\", \"e\"] }\n",
    "when = { last_vowel_in = [\"a\", \"\"] }\n",
    "when = { all = [ { has_vowel = true }, { not = { tone_present = true } } ] }\n",
    "when = { any = [ { any = [ { any = [ { any = [ { any = [ { has_vowel = true } ] } ] } ] } ] } ] }\n",
    "when = { not = { not = { not = { not = { not = { has_vowel = true } } } } } }\n",
    "when = { all = [] }\n",
    "when = { }\n",
    "when = 3\n",
    "[[rule]]\nkey = \"a\"\nkind = \"shape\"\nshape = \"breve\"\nwhen = { last_vowel_in = [\"a\"] }\n",
    "[[rule]]\nkey = \"o\"\nkind = \"double\"\nwhen = { last_vowel_in = [\"o\"] }\n",
    "[[rule]]\nkey = \"d\"\nkind = \"stroke\"\nwhen = { preceded_by = [\"d\"] }\n",
    "[[rule]]\nkey = \"w\"\nkind = \"shape\"\nshape = \"auto\"\nwhen = { last_vowel_in = [\"a\", \"o\", \"u\"] }\n",
    "[[rule]]\nkey = \"x\"\nkind = \"tone\"\ntone = \"tilde\"\n",
    "[[rule]]\n",
    "[[rule]",
    "[ rule ]\n",
    "= {\n",
    "\"\n",
    "\\\n",
    "é\n",
    "\u{0}",
    "\n",
    " ",
];

/// The keys and kinds a generated rule may take; most are valid, some are not.
const KEYS: &[&str] = &[
    "s", "S", "w", "a", "d", "o", "e", "x", "9", "z", "",
];
const KINDS: &[&str] = &[
    "tone",
    "shape",
    "double",
    "insert",
    "append",
    "stroke",
    "horn_pair",
    "remove_all",
    "remove_tone",
    "nope",
];

fn field(text: &mut String, name: &str, value: &str) {
    text.push_str(name);
    text.push_str(" = \"");
    text.push_str(value);
    text.push_str("\"\n");
}

/// A random file: half the time a valid header and a few rules, always some noise on top, so the
/// accepting path is reached as well as the error paths.
fn document(rng: &mut Rng) -> String {
    let mut text = String::new();
    if rng.step() % 2 == 0 {
        text.push_str("schema = 1\n");
        field(&mut text, "id", "x");
    }
    for _ in 0..rng.step() % 4 {
        text.push_str("[[rule]]\n");
        field(&mut text, "key", rng.pick(KEYS));
        field(&mut text, "kind", rng.pick(KINDS));
        if rng.step() % 2 == 0 {
            text.push_str(rng.pick(FRAGMENTS));
        }
    }
    for _ in 0..rng.step() % 6 {
        text.push_str(rng.pick(FRAGMENTS));
    }
    text
}

#[test]
fn the_loader_returns_an_error_or_a_method_for_any_file() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut accepted = 0usize;
    for _ in 0..5_000 {
        let text = document(&mut rng);
        if let Ok(file) = load(&text) {
            accepted += 1;
            // An accepted method must build an engine and type without a panic.
            let mut engine = Engine::from_spec(file.spec(), Options::default());
            for ch in "vieejt sa aw ddd oo".chars() {
                let _ = engine.key(ch);
            }
        }
    }
    // The generator must reach the accepting path too, or the second half proves nothing.
    assert!(accepted > 0, "no generated file was accepted");
}

#[test]
fn the_loader_handles_every_fragment_alone() {
    for fragment in FRAGMENTS {
        let _ = load(fragment);
    }
}
