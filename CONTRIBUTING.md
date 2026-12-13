# Contributing

Short version: keep the core pure, prove behaviour with tests, and never copy GPL code.

## Ground rules

1. **Licence hygiene.** This project is MIT. UniKey, OpenKey, ibus-bamboo, fcitx5-lotus and
   fcitx5-unikey are **GPL**: they may be used to observe behaviour, never to copy code, tables,
   comments or generated data. Recorded behaviour is data; source is not. If you are unsure, ask before
   pasting.
2. **No new dependencies without a reason.** The core is dependency-free today. A new crate must be
   justified in the PR (size, licence, `unsafe`, maintenance) against
   [`docs/planning/06-rust-stack-and-licenses.md`](docs/planning/06-rust-stack-and-licenses.md).
3. **No telemetry, ever.** Nothing may transmit typed text, keystrokes, clipboard contents or personal
   dictionaries. See [`docs/planning/16-privacy-security.md`](docs/planning/16-privacy-security.md).
4. **`unsafe` only at an OS boundary**, inside `drakey-ffi` or an adapter crate, with a `SAFETY:`
   comment that states the pointer contract.
5. **Behaviour changes need evidence.** A change to composition, tone placement or method rules must
   come with transcript rows and, if it contradicts a recorded oracle, an explanation in the PR.

## Workflow

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo run -p drakey-cli -- check crates/drakey-core/tests/data/*.tsv
```

CI runs the same checks on Ubuntu, Windows and macOS. A PR that is red is not reviewed.

## Adding a transcript row

Transcripts live in `crates/drakey-core/tests/data/<method>.tsv`:

```
keys<TAB>expected word
```

Rules:

- one row per case, no spaces (a space ends the word);
- add rows in groups that share a feature (a tone mark, a shape, a boundary);
- if a case is uncertain (see `docs/planning/15-test-benchmark.md` §4), do not encode a guess as a
  golden expectation — open an issue and mark it `needs-oracle`.

For the JSONL format (per-key effects and progressive text), see
`crates/drakey-core/tests/data/telex.jsonl` and `docs/planning/15-test-benchmark.md` §3.

## Adding an input method or encoding

Methods are specified in `docs/planning/08-spec-methods.md`. Until the TOML loader lands, a new method
needs: rules in `crates/drakey-core/src/method.rs`, a transcript file, and a row in the conformance
table. Encodings are converter-only in v1 (ADR-0009).

## Adding a platform adapter

Read `docs/planning/05-architecture.md` and `03-platforms.md` first. Requirements:

- no business logic in the adapter — the core API does the work;
- every call into Rust goes through the C ABI, with `catch_unwind` and null-tolerance preserved;
- a capability matrix row and an evidence file under `docs/planning/evidence/`;
- a human has typed Vietnamese in a real application on the target OS and recorded the result.

## Commits and PRs

- One concern per PR, small enough to review in one sitting.
- Commit prefix: `feat:`, `fix:`, `docs:`, `ci:`, `refactor:`, `test:`, `chore:`.
- Say what you verified and how. "Works on my machine" is not verification; a transcript row is.
- Do not merge a platform change without a recorded manual test.

## Reporting bugs

Use the issue templates. Include the OS build, the application and version, the input method, the exact
keys typed, and what appeared on screen. Do **not** paste real passwords or private text; reproduce with
a neutral word.
