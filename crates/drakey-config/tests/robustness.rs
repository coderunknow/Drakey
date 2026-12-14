//! The configuration and policy readers never panic on any file: both come from the user, so a
//! malformed one must end in an error or a warning. The generator is seeded and dependency-free.

use drakey_config::Config;
use drakey_session::AppPolicy;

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

const FRAGMENTS: &[&str] = &[
    "schema = 1\n",
    "schema = 2\n",
    "schema = 0\n",
    "schema = \"one\"\n",
    "method = \"telex\"\n",
    "method = \"vni\"\n",
    "method = \"simple-telex\"\n",
    "method = \"x-y_1\"\n",
    "method = \"Bad Id\"\n",
    "method = \"\"\n",
    "method = 3\n",
    "method_file = \"a.toml\"\n",
    "method_file = \"\"\n",
    "method_dir = \"methods\"\n",
    "method_dir = \"../..\"\n",
    "tone_style = \"new\"\n",
    "tone_style = \"nope\"\n",
    "inline_edit = \"auto\"\n",
    "unicode = \"nfd\"\n",
    "max_token_chars = 4\n",
    "max_token_chars = 999\n",
    "[[app]]\n",
    "[[app]]\nname = \"Editor\"\n",
    "name = \"Editor\"\n",
    "enabled = false\n",
    "preedit = true\n",
    "reason = \"r\"\n",
    "[[app]]\nname = \"\"\n",
    "[[profile]]\n",
    "[[profile]]\nname = \"vni\"\nmethod = \"vni\"\n",
    "[[profile]]\nname = \"vni\"\nmethod = \"x\"\nmethod_file = \"b.toml\"\n",
    "[[profile.app]]\nname = \"Editor\"\n",
    "[profile]\n",
    "unknown = 1\n",
    "\"\n",
    "=\n",
    "[\n",
    "é\n",
    "\u{0}",
    "\n",
];

/// A random file of one to twenty pieces.
fn document(rng: &mut Rng) -> String {
    let mut text = String::new();
    for _ in 0..1 + rng.step() % 20 {
        text.push_str(rng.pick(FRAGMENTS));
    }
    text
}

#[test]
fn the_configuration_reader_returns_a_value_or_an_error_for_any_file() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut read = 0usize;
    for _ in 0..5_000 {
        let text = document(&mut rng);
        let _ = Config::parse(&text);
        if let Ok(loaded) = Config::load(&text) {
            read += 1;
            // Every profile of an accepted file must apply without a panic.
            for profile in &loaded.config.profiles {
                let _ = loaded.config.with_profile(&profile.name);
            }
        }
    }
    assert!(read > 0, "no generated file was read");
}

#[test]
fn the_policy_reader_returns_a_value_or_an_error_for_any_file() {
    let mut rng = Rng(0x0BAD_5EED_1234_5678);
    for _ in 0..5_000 {
        let text = document(&mut rng);
        let _ = AppPolicy::parse(&text);
        let _ = AppPolicy::load(&text);
    }
}
