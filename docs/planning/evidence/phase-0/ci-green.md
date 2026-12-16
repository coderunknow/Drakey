# Evidence: Phase 0 — CI green on four runners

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

## Fresh audit run (2026-12-15 UTC)

| Commit | Run | Result |
|---|---|---|
| `f2123e3` | [49556172287](https://github.com/coderunknow/Drakey/actions/runs/49556172287) | success on Ubuntu, Windows x64, Windows ARM64, macOS, and the cross-target check; Windows ARM64 was blocking |
| `951175a` | [49731923615](https://github.com/coderunknow/Drakey/actions/runs/49731923615) | success on Ubuntu, Windows x64, Windows ARM64, macOS, and the cross-target check; validates the new audit-baseline benchmark job's companion commit |

Both runs validate the promotion of `windows-11-arm` from experimental to blocking. The separate settings
matrix/audit runs independently and is not implied by either root CI pass.
- The cross-target check compiles `i686-pc-windows-msvc`, `aarch64-pc-windows-msvc`,
  `x86_64-apple-darwin` and `aarch64-apple-darwin`. A compile is not a run on those platforms.

Root runners: `ubuntu-latest`, `windows-latest`, `windows-11-arm`, and `macos-latest` (GitHub-hosted,
stable Rust with `rustfmt` + `clippy`). The settings workflow has a separate Ubuntu/Windows/macOS matrix.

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
| 1 | CI green on `ubuntu-latest`, `windows-latest`, `windows-11-arm`, `macos-latest` | Met for the root workspace: run `49731923615` passed on all four; Windows ARM64 is blocking. The separate settings matrix is tracked independently. | run 49731923615 |
| 2 | `cargo-deny` enforces the licence allowlist; zero forbidden licences | Root workspace: `cargo deny` passed in run `49731923558` and has no registry dependencies. The settings graph audit identified `clipboard-win` 5.5.0 (BSL-1.0) as the failure. A version-scoped exception and ADR-0013 are in the current worktree; fresh CI verification is still pending. | root deny run 49731923558; settings audit finding 49556172156 |
| 3 | The golden harness fails when a known-bad expectation is inserted | Met | `a_known_bad_expectation_is_reported` (`crates/drakey-core/tests/transcripts.rs`) |
| 4 | D1–D7 resolved and recorded in [21](../../21-open-decisions.md) | **Owner.** Not done by the agent | — |
| 5 | A human has reviewed and merged the documentation PR | **Owner.** Not done by the agent | — |
