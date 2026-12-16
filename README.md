# Drakey

A Vietnamese input method engine: a Rust core with thin, native OS adapters. Offline only — typed text
never leaves the device.

**Status: engine core only (pre-alpha).** There is no Windows/macOS/Linux adapter yet, so there is
nothing to install. What exists today is the portable engine plus its test and CI infrastructure:

| Crate | What it does |
|---|---|
| `crates/drakey-core` | Telex, Simple Telex, VNI, VIQR; tone placement (old/new style); casing; inline composition; backspace/escape; syllable validation |
| `crates/drakey-methods` | Reads a method from a TOML file: the four built-in methods ship as data in `data/methods/` |
| `crates/drakey-session` | What an adapter drives: host capabilities, secure fields, inline or preedit, and a guard against deleting text the host rewrote |
| `crates/drakey-config` | The configuration file (schema 1): the method, the tone style, the inline policy, the Unicode form, the per-application rules and the named profiles |
| `crates/drakey-cli` | `drakey type / check / replay` (characters, Backspace, Escape) `/ bench / validate / method check [--strict] / config check|show / apps / methods [--config] / diagnose [--json]` |
| `crates/drakey-ffi` | Versioned C ABI (`include/drakey.h`) with the engine and the session, for the future OS adapters |

The portable workspace and settings CLI use only local crates; the core is `unsafe`-free. The GUI, clipboard, and bundled-font dependency tree was removed in favor of a dependency-free config editor (`drakey-settings --help`). Start with the [user guide in English and Vietnamese](docs/user-guide.md) and [human test plan](docs/testing/human-test-plan.md). Details and honest gaps: [`docs/planning/22-implementation-status.md`](docs/planning/22-implementation-status.md).

## Try it

Needs the Rust toolchain (install with [rustup](https://rustup.rs); `rust-toolchain.toml` selects stable).

To type Vietnamese by hand, start the shell and type a line of keys:

```bash
cargo run -p drakey-cli -- shell        # vieejt -> việt, aa -> â, :quit ends
```

The shell does not type into other applications yet; the OS adapters that do that are not built.

On a green GitHub Actions CI run, the `ci` workflow publishes short-lived native release-build
artifacts for both `drakey` and `drakey-settings` on Ubuntu, Windows x64, Windows ARM64, and macOS.
Each artifact includes a build manifest and `SHA256SUMS` for both executables, and is available from
that workflow run's **Artifacts** section. CI verifies the checksums and smoke-tests each packaged binary
after downloading it. On Linux/macOS, downloaded files may need `chmod +x` before running. These are
unsigned CI outputs for inspection/testing, not installers or supported releases.

To try the engine in a browser, run `cargo run -p drakey-cli -- serve` and open <http://127.0.0.1:7878/>. The page is served on the loopback address only, and typed text is not logged.

To inspect or edit configuration without a GUI/runtime dependency, run the settings CLI from its own workspace:

```bash
cd apps/settings
cargo run -- --file ../../data/config/drakey.toml show
cargo run -- --file ../../data/config/drakey.toml set method vni
cargo run -- --file ../../data/config/drakey.toml preview 'vie6t nam'
```

The editor supports method, tone placement, inline editing, and Unicode output form. It preserves comments and unrelated tables, validates the new file before writing, writes atomically, and refuses a detected concurrent edit. `cargo run -- help` lists commands and values.

```bash
cargo test --workspace
cargo run -p drakey-cli -- type --method telex vieejt        # việt
cargo run -p drakey-cli -- type --method vni d9u7o7ng2       # đường
cargo run -p drakey-cli -- check crates/drakey-core/tests/data/telex.tsv
cargo run -p drakey-cli -- replay crates/drakey-core/tests/data/telex.jsonl
cargo run -p drakey-cli -- replay crates/drakey-cli/tests/editing-keys.jsonl  # includes Backspace/Escape
cargo run -p drakey-cli -- diagnose --json --config data/config/drakey.toml # redacted machine-readable report
cargo run -p drakey-cli -- bench --iters 20000
cargo run -p drakey-cli -- validate nghiêng                 # valid
printf 'việt\nnam\n' | cargo run -p drakey-cli -- validate --stdin  # batch syllable validation
printf 'việt\n' | cargo run -p drakey-cli -- validate --stdin --json
cargo run -p drakey-cli -- method check data/methods/telex.toml
cargo run -p drakey-cli -- method check --strict data/methods/telex.toml
cargo run -p drakey-cli -- methods --config crates/drakey-cli/tests/fixtures/methods-dir/config.toml
cargo run -p drakey-cli -- apps data/apps/preedit.toml
cargo run -p drakey-cli -- type --method-file data/methods/telex.toml vieejt
cargo run -p drakey-cli -- config check data/config/drakey.toml
cargo run -p drakey-cli -- type --config data/config/drakey.toml vieejt
cargo run -p drakey-cli -- type --config data/config/drakey.toml --profile vni vie6t5
cargo run -p drakey-cli -- config show data/config/drakey.toml --profile vni
cargo run -p drakey-cli -- type --nfd vieejt                  # decomposed output
cargo run -p drakey-cli -- --version
```

CLI input is bounded to avoid accidental large-file allocation: configuration, method and policy files
are limited to 1 MiB; transcript files and `type --stdin` are limited to 64 MiB; batch syllable
validation keeps its 1 MiB limit. A configured methods directory may contain at most 256 TOML method
files and 4,096 total entries.

## Design in one paragraph

A method is *data*: the same rule interpreter runs the built-in methods and a method that was loaded
from a TOML file, so a new input method needs a file, not a rebuild.

The engine is a pure function of the raw keys typed for the current word, so backspace is exact (pop a
key and re-render) and behaviour is replayable in tests. Each keystroke returns either *pass through* or
*replace N characters before the caret with this text*, using the smallest possible edit. There is no
daemon on the key path, no network code, and no global state. The planned OS integration uses Windows
TSF, macOS InputMethodKit, IBus and Fcitx 5 — frameworks, not keyboard hooks.

Architecture, specs, ADRs, roadmap and open questions live in [`docs/planning/`](docs/planning/README.md).

## Privacy

No telemetry, no cloud, no logging of text. The engine has no I/O at all; adapters are required to keep
it that way. See [`docs/planning/16-privacy-security.md`](docs/planning/16-privacy-security.md) and
[`SECURITY.md`](SECURITY.md).

## Licence

MIT. UniKey and other GPL-licensed IMEs are behavioural references only; no GPL code is copied. See
[`CONTRIBUTING.md`](CONTRIBUTING.md).
