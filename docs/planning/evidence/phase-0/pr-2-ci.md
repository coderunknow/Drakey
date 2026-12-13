# Evidence: PR #2 CI and CLI end-to-end gates

**Date:** 2026-12-13 UTC · **Latest validated code SHA:** `ee7191bf18e5bdd9072c9abb9c2f6c3aec86397c` · **Evidence head tested:** `c2362459403e9a473d410fdaa1ca1bd26f92e97a` · **Branch:** `arena/e70ad434-drakey`

| Event | Run | Result |
|---|---:|---|
| push | [49122940401](https://github.com/coderunknow/Drakey/actions/runs/49122940401) | success |
| pull_request | [49122944907](https://github.com/coderunknow/Drakey/actions/runs/49122944907) | success |

## Gates

Both runs completed all four jobs successfully:

- `test (ubuntu-latest)`, `test (windows-latest)`, and `test (macos-latest)`;
- `benchmark A/B (Ubuntu)` (see [paired benchmark evidence](benchmark-ab.md)).

Each test job runs formatting, Clippy with warnings denied, workspace tests, docs, CLI integration smoke checks, and Linux MSRV check (`1.75`). CLI integration covers all four method transcript suites, a deliberately incorrect expected output that must be rejected with a transcript mismatch, replay, p99-gated benchmark, JSON output for type/method/check/bench, invalid method/option/iteration rejection, literal dash-prefixed input after `--`, and version output.

The CI workflow YAML, inline shell and embedded benchmark Python were also parsed locally; `git diff --check` passed. No local Rust toolchain was available, so compilation and Rust tests are verified by the passing hosted jobs, not local execution.

The fuzz-smoke test interleaves 20,000 random key events per method with backspace, Escape and tone-style changes, simulates host application of replacement deltas, and asserts edits cannot alter the committed prefix. The engine also compares an incrementally updated casing path across lower/title/upper/mixed cases. FFI tests verify unknown selectors return null, invalid Unicode scalars pass through safely, and adapters can disable/re-enable composition. A Linux C smoke program compiles against `drakey.h`, links to the Rust `cdylib`, types a Vietnamese word, and exercises runtime enable control. A negative CLI fixture confirms the golden checker fails on a deliberately incorrect expected output.

This is code/CLI verification only. It does not demonstrate native IME operation, application compatibility, differential agreement with UniKey, reference-hardware performance, or exit of any native-platform phase.
