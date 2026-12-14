# Evidence: Phase 0 — CI green on three operating systems

**Date:** 2026-12-13 (UTC) · **Commit:** `45572e9` · **Branch:** `arena/e386448e-drakey`

## Runs

| Event | Run | Result |
|---|---|---|
| push | 49098335363 | success |
| pull_request | 49098337084 | success |

Runners: `ubuntu-latest`, `windows-latest`, `macos-latest` (GitHub-hosted, stable Rust with
`rustfmt` + `clippy`).

## What ran (per runner)

1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace --all-targets`
4. `cargo doc --workspace --no-deps` (`RUSTDOCFLAGS=-D warnings`)
5. CLI, via `cargo run -p drakey-cli`:
   - `check` on each transcript file with its method (`telex`, `simple-telex`, `vni`, `viqr`);
   - `replay` of `crates/drakey-core/tests/data/telex.jsonl`;
   - `bench --iters 2000 --max-p99-us 5000` (p99 budget enforced);
   - `type --json vieejt` (NDJSON smoke test).
6. Linux only: `cargo +1.75 check --workspace --all-targets` (declared MSRV).

## Test inventory at this commit

- 26 unit tests in `drakey-core`
- 5 property tests (`tests/properties.rs`)
- 5 transcript suites, 47 + 46 rows added later (see the files for the current count)
- 4 orthography tests (`tests/orthography.rs`): 40 real syllables validate, 8 impossible ones are
  rejected, 20 words round-trip through the letter model
- 3 FFI tests, 6 CLI tests

## What this does **not** prove

- That the engine types correctly inside a real application: there is no TSF/IMK/IBus/Fcitx adapter
  yet. Application compatibility (M5–M9) is untested.
- That the rules match UniKey: no oracle recording exists; the policies in
  [`22-implementation-status.md`](../../22-implementation-status.md) §3 are provisional.
- Performance outside CI runners: the benchmark gate is a regression tripwire (5 ms), not a latency
  measurement against the targets in [`15`](../../15-test-benchmark.md).
- Anything about the licence surface beyond "no dependencies": `cargo-deny` runs in the `deny`
  workflow, but with no dependency it checks the policy only; it has no third-party licence to find.
