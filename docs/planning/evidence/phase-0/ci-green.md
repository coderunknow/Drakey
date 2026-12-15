# Evidence: Phase 0 — CI green on three operating systems

**Date:** 2026-12-13 (UTC) · **Commit:** `45572e9` · **Branch:** `arena/e386448e-drakey`

## Runs

| Event | Run | Result |
|---|---|---|
| push | 49098335363 | success |
| pull_request | 49098337084 | success |

## Later runs (branch `arena/c685f0bc-drakey`)

| Commit | Run | Result |
|---|---|---|
| `6a1250e` | ci push 49317759133 | success on `ubuntu-latest`, `windows-latest`, `macos-latest`, `windows-11-arm`, and the cross-target check |
| `eb64818` | ci push 49423527241 | success on `ubuntu-latest`, `windows-latest`, `macos-latest`, `windows-11-arm`, and the cross-target check; `deny` also success on push and pull_request; `fmt` ran only on pull_request; `fuzz` and `bench` ran only on push (their triggers) |

- `windows-11-arm` (Phase 0 criterion 1) has now passed on two runs: `6a1250e` (49317759133) and
  `eb64818` (49423527241). The rule in this file was "non-blocking until it has passed more than once".
  That condition is met. The job is still `continue-on-error`; removing that is a change the owner
  should make on purpose, not a side effect of this evidence.
- The cross-target check compiles `i686-pc-windows-msvc`, `aarch64-pc-windows-msvc`,
  `x86_64-apple-darwin` and `aarch64-apple-darwin`. A compile is not a run on those platforms.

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

## Phase 0 exit criteria, non-hardware check (2026-12-14, `6a1250e`)

| # | Criterion ([14](../../14-roadmap.md) Phase 0) | State | Evidence |
|---|---|---|---|
| 1 | CI green on `ubuntu-latest`, `windows-latest`, `windows-11-arm`, `macos-latest` | Met on three blocking runners, and on `windows-11-arm` twice (`6a1250e`, `eb64818`); that runner is still `continue-on-error` | run 49317759133 |
| 2 | `cargo-deny` enforces the licence allowlist; zero forbidden licences | Met: the `deny` workflow is green; the workspace has no third-party dependency | `deny` workflow runs |
| 3 | The golden harness fails when a known-bad expectation is inserted | Met | `a_known_bad_expectation_is_reported` (`crates/drakey-core/tests/transcripts.rs`) |
| 4 | D1–D7 resolved and recorded in [21](../../21-open-decisions.md) | **Owner.** Not done by the agent | — |
| 5 | A human has reviewed and merged the documentation PR | **Owner.** Not done by the agent | — |
