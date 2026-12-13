# Evidence: PR #2 CI and CLI end-to-end gates

**Date:** 2026-12-13 UTC · **Latest tested commit:** `28074cc5de852071a35db981967e0c0cf13c8748` · **Branch:** `arena/e70ad434-drakey`

| Event | Run | Result |
|---|---:|---|
| push | [49120267624](https://github.com/coderunknow/Drakey/actions/runs/49120267624) | success |
| pull_request | [49120275725](https://github.com/coderunknow/Drakey/actions/runs/49120275725) | success |

## Gates

Both runs completed all four jobs successfully:

- `test (ubuntu-latest)`, `test (windows-latest)`, and `test (macos-latest)`;
- `benchmark A/B (Ubuntu)` (see [paired benchmark evidence](benchmark-ab.md)).

Each test job runs formatting, Clippy with warnings denied, workspace tests, docs, CLI integration smoke checks, and Linux MSRV check (`1.75`). CLI integration covers all four method transcript suites, a deliberately incorrect expected output that must be rejected with a transcript mismatch, replay, p99-gated benchmark, JSON output for type/method/check/bench, invalid method/option/iteration rejection, literal dash-prefixed input after `--`, and version output.

The CI workflow YAML, inline shell and embedded benchmark Python were also parsed locally; `git diff --check` passed. No local Rust toolchain was available, so compilation and Rust tests are verified by the passing hosted jobs, not local execution.

The fuzz-smoke test now interleaves 20,000 random key events per method with backspace, Escape and tone-style changes, simulates host application of replacement deltas, and asserts edits cannot alter the committed prefix. This adds control-operation/state transitions and prefix-safety assertions beyond the earlier key-only check. FFI tests additionally verify unknown method and tone-style selector values return null rather than silently choosing Telex/old tone style. A Linux C smoke program compiles against `drakey.h`, links to the Rust `cdylib`, and types a Vietnamese word. A negative CLI fixture confirms the golden transcript checker fails on a deliberately incorrect expected output.

This is code/CLI verification only. It does not demonstrate native IME operation, application compatibility, differential agreement with UniKey, reference-hardware performance, or exit of any native-platform phase.
