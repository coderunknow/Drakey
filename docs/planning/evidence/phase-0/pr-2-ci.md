# Evidence: PR #2 CI and CLI end-to-end gates

**Date:** 2026-12-13 UTC · **Tested source commit:** `4d4eb6a2d69ffd220cc6bebc6075a87842cc67ef` · **Branch:** `arena/e70ad434-drakey`

| Event | Run | Result |
|---|---:|---|
| push | [49118933118](https://github.com/coderunknow/Drakey/actions/runs/49118933118) | success |
| pull_request | [49118938634](https://github.com/coderunknow/Drakey/actions/runs/49118938634) | success |

## Gates

Both runs completed all four jobs successfully:

- `test (ubuntu-latest)`, `test (windows-latest)`, and `test (macos-latest)`;
- `benchmark A/B (Ubuntu)` (see [paired benchmark evidence](benchmark-ab.md)).

Each test job runs formatting, Clippy with warnings denied, workspace tests, docs, CLI integration smoke checks, and Linux MSRV check (`1.75`). CLI integration covers all four method transcript suites, replay, p99-gated benchmark, JSON output for type/method/check/bench, invalid method/option/iteration rejection, literal dash-prefixed input after `--`, and version output.

The CI workflow YAML, inline shell and embedded benchmark Python were also parsed locally; `git diff --check` passed. No local Rust toolchain was available, so compilation and Rust tests are verified by the passing hosted jobs, not local execution.

This is code/CLI verification only. It does not demonstrate native IME operation, application compatibility, differential agreement with UniKey, reference-hardware performance, or exit of any native-platform phase.
