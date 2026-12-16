# CI build-artifact round: frozen baseline and acceptance

**Status:** baseline frozen before CI artifact implementation. **Start SHA:**
`6b8c8e71c19f22fa9a7bf6e2cfa55f4e43182a8e` (branch `arena/0976fe44-drakey`).

## Scope and non-goals

Add short-lived, inspectable, native-host CLI artifacts (`drakey` and `drakey-settings`) to the existing CI workflow, produced only after the test/cross-target jobs pass. Package a build manifest with commit, Rust target, compiler version, and both CLI versions. Run binary smoke tests before upload and after download. Artifacts are CI outputs for validation and review, not signed/reproducible release packages and not supported installers. No engine or CLI behavior changes are in scope.

## Frozen benchmark/configuration

This is a CI-only change. Performance acceptance is **N/A**: there is no expected runtime change from adding a workflow job, and no performance gain will be claimed. For auditability, the exact pre-change source was measured in paired workflow run [49760778580](https://github.com/coderunknow/Drakey/actions/runs/49760778580), frozen-round check `153294869604`.

- Baseline tree: `509a23d3a799f80d015008e5b18077fa6914fab2`.
- Candidate/frozen pre-change tree: `6b8c8e71c19f22fa9a7bf6e2cfa55f4e43182a8e`.
- Workflow: `.github/workflows/bench.yml`, job `paired A/B vs Windows TSF round baseline (ubuntu, release)`.
- Configuration: GitHub-hosted `ubuntu-latest`; release builds; stable Rust from runner; `RUSTFLAGS=-D warnings`; Telex fixed corpus; `drakey bench --iters 20000 --json`; five interleaved pairs; each sample checked for Telex, 1,100,000 keys, checksum `1,560,000`.
- All timing metrics are lower-is-better. Frozen candidate values: p50 median `0.129 µs`, sample stdev `0.005`, best `0.121`; p99 median `0.210 µs`, stdev `0.004`, best `0.210`; total median `196.375 ms`, stdev `1.530`, best `195.405`. Behavior checksum is a correctness canary, not a performance score.
- The candidate timing in this run is not directly comparable to all earlier runner sessions. It is retained as the exact-start evidence, not as a performance claim.

## Acceptance criteria

- **PASS required:** release `drakey` and `drakey-settings` binaries build natively on the existing Ubuntu, Windows x64, macOS, and Windows ARM runners.
- **PASS required:** before upload, `drakey --version` succeeds, Telex `vieejt` renders exactly `việt`, and the settings CLI help, VNI selection, and `vie6t5` preview succeed.
- **PASS required:** each artifact includes both executables and a plain-text manifest recording exact source commit, Rust target, compiler version, and both binary versions; missing artifact files fail the job.
- **PASS required:** artifact uploads occur only when all platform test jobs and cross-target checks pass; read-only repository permissions are preserved; retention is bounded.
- **PASS required:** CI downloads each platform artifact on its native runner and re-runs manifest and functional smoke checks; workflow lint/format and full CI checks pass.
- **N/A:** engine performance change; this workflow-only feature does not alter runtime code. No engine performance improvement is claimed.

## Verification outcome

- The first implementation run, [49765202990](https://github.com/coderunknow/Drakey/actions/runs/49765202990), built and uploaded all four platform artifacts but failed the post-download verifier on Ubuntu and macOS; Windows x64 and Windows ARM passed. The sandbox could not retrieve the detailed action log because GitHub redirected it to a host unavailable in this environment, so the precise first-run failure is not independently confirmed. The verifier was hardened to restore Unix executable bits after artifact download before smoke execution.
- Follow-up CI run [49766081072](https://github.com/coderunknow/Drakey/actions/runs/49766081072), source head `60df4e1a3c86140a4438dd3753a48e5730de80f6`, passed on Ubuntu, Windows x64, macOS, and Windows ARM: native release builds, pre-upload CLI/settings smoke tests, artifact upload, artifact download, manifest checks, and post-download CLI/settings behavior checks all passed.
- Latest evidence-head CI run [49768074376](https://github.com/coderunknow/Drakey/actions/runs/49768074376) at `4191283a0503c4cfa454e39a026b566457e8a58c` passed the platform tests, cross-target check, all four release build/upload jobs, and all four native download/execute checks. Other workflows on that head also passed: format, deny, settings, fuzz, and paired benchmarks. The benchmark remains checksum-identical and is evidence only, not a runtime-improvement claim.
- YAML parsing (Prettier), extracted bash syntax checks, and `git diff --check` passed locally. Rust toolchain is not installed in this sandbox; compilation and runtime validation were performed by CI.

| Acceptance criterion | Status | Evidence |
|---|---|---|
| Build both binaries natively on Ubuntu, Windows x64, macOS, and Windows ARM | **PASS** | CI run `49768074376`, four `build native binaries` jobs |
| Pre-upload CLI/settings functional smoke tests | **PASS** | Same four build jobs; both binaries are run before staging |
| Exact commit/target/compiler/version manifest and required files | **PASS** | Four staged artifact manifests; upload uses `if-no-files-found: error` |
| Artifacts gated on test and target success; bounded retention | **PASS** | `needs: [test, targets]`, 14-day retention; run `49768074376` |
| Download and run each platform artifact | **PASS** | Four `verify downloaded binaries` jobs in run `49768074376` |
| Workflow syntax, shell syntax, and whitespace checks | **PASS** | Prettier YAML parse, extracted `bash -n`, `git diff --check` |
| Engine performance change | **N/A** | CI-only change; no runtime modification or performance gain claimed |
| Signed, installer-ready, GA release | **BLOCKED / out of scope** | No signing, installers, adapters, human app matrix, or release evidence; see GA readiness assessment |

## Known constraints

The repository is still pre-alpha. These CI artifacts do not provide code signing, SBOMs, reproducible release builds, installers, adapters, or human application validation; they must not be described as release-ready product binaries.
