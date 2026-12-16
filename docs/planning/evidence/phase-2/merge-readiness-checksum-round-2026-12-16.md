# Merge-readiness implementation round: CI binary integrity

**Frozen pre-change benchmark:** `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`, recorded in
`bench/merge-readiness-round-baseline-2026-12-16.sha`. Benchmark configuration and verified starting values
are in `merge-readiness-round-2026-12-16.md`. This implementation round does not change product runtime code.

## Acceptance and evidence

| Requirement | Status | Implementation / test / evidence |
|---|---|---|
| Freeze exact benchmark baseline before implementation | **PASS** | Exact SHA and five-pair candidate metrics are documented in the linked baseline record. |
| Preserve correctness and benchmark comparability | **PASS** | No runtime source changes. Existing paired benchmark workflows retain their independent references and workload validation. |
| Protect downloadable CI binaries from unnoticed corruption | **BLOCKED pending rerun** | `tools/artifact_checksums.py` creates a deterministic SHA-256 manifest for the two explicitly named executables. Native artifact build and download-verification jobs generate and validate it before execution. The verifier rejects altered binaries, missing/extra entries, unsafe filenames, and symlinked binaries. Ubuntu/macOS build stages passed in run `49783245080`; Windows x64/ARM64 failed in the combined smoke-and-stage step. The runner's detailed log was not retrievable here, so the exact failure is unconfirmed. Pinning Python 3.12 via the verified setup-python v6.3.0 action in both artifact jobs is the follow-up; new CI is pending. |
| Unit-test checksum behavior | **PASS (local and CI test matrix)** | `python3 -m unittest tools/test_artifact_checksums.py -v`: 5 tests passed locally. The same root test step passed on Ubuntu, Windows x64, macOS, and Windows ARM64 in run `49783245080`; platform artifact packaging remains independently pending. |
| Validate workflow on all supported platforms and run full Rust CI | **BLOCKED pending rerun** | `cargo`/`rustc` are not installed locally. Rust tests and cross-target checks passed on all four runners in run `49783245080`, but both Windows native artifact build steps failed before upload; see above. The retry must validate build and download verification on Ubuntu, Windows x64, macOS, and Windows ARM64. |
| Establish post-change performance comparison | **N/A** | No runtime code changed; performance improvement is neither expected nor claimed. The frozen reference remains untouched. |
| Automated code-review findings | **BLOCKED / optional** | CodeRabbit review is optional for this task and automated review quota/availability has been unreliable; no new review of this implementation is recorded. Existing historical review comments refer to earlier commits, not these changes. |
| Production GA | **BLOCKED** | Native input-method adapters, signed distribution, real-host/human validation, and product-owner decisions remain external gates. CI binaries are not release packages. |

## Benchmark signal (separate references; not pooled)

The implementation changes no runtime code, so these A/B results are auxiliary observations, not a performance
claim against the exact frozen start SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`. The current-head
benchmark workflow run `49783234276` used its own separately frozen references. Each five-pair comparison
validated the fixed Telex workload (1,100,000 keys, checksum 1,560,000); the two reference populations below
must not be mixed.

| Separate comparison | Metric | Baseline median / stdev / best | Candidate median / stdev / best | Signal |
|---|---|---:|---:|---|
| Windows-TSF round reference `509a23d3a799f80d015008e5b18077fa6914fab2` | p50 (µs) | 0.095 / 0.001 / 0.094 | 0.096 / 0.000 / 0.095 | Slightly worse candidate median |
| Same comparison | p99 (µs) | 0.158 / 0.016 / 0.155 | 0.157 / 0.001 / 0.156 | 0.001 µs lower median; best slightly worse |
| Same comparison | total (ms) | 145.267 / 2.404 / 144.100 | 146.370 / 0.708 / 145.598 | Candidate median slower |
| Fresh-baseline reference `377c4d38bd8a5eda857f1b00fb0ecff2bf931292` | p50 (µs) | 0.088 / 0.000 / 0.088 | 0.087 / 0.001 / 0.086 | Small nominal candidate improvement |
| Same comparison | p99 (µs) | 0.146 / 0.001 / 0.145 | 0.145 / 0.013 / 0.144 | Small nominal improvement, higher candidate variance |
| Same comparison | total (ms) | 131.143 / 0.391 / 130.681 | 130.347 / 1.839 / 130.073 | Small nominal improvement, higher candidate variance |

The fresh-baseline candidate had a visible first-repetition p99 of 0.175 µs and total of 134.372 ms; other
samples were lower. This is retained as a noise signal, not discarded. Since neither comparison uses the
exact frozen start SHA for this implementation round, no net improvement is asserted.

## Scope and limits

The checksum manifest covers the executable bytes, not signing, provenance attestations, or reproducible builds.
The build metadata manifest remains separate. Unix executable permissions are restored after artifact download,
then functional smoke tests run. This integrity check detects accidental or uncoordinated byte changes; it is
not a substitute for cryptographic signing or a trusted release pipeline.
