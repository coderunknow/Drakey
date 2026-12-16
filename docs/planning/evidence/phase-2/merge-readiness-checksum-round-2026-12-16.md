# Merge-readiness implementation round: CI binary integrity

**Frozen pre-change benchmark:** `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`, recorded in
`bench/merge-readiness-round-baseline-2026-12-16.sha`. Benchmark configuration and verified starting values
are in `merge-readiness-round-2026-12-16.md`. This implementation round does not change product runtime code.

## Acceptance and evidence

| Requirement | Status | Implementation / test / evidence |
|---|---|---|
| Freeze exact benchmark baseline before implementation | **PASS** | Exact SHA and five-pair candidate metrics are documented in the linked baseline record. |
| Preserve correctness and benchmark comparability | **PASS** | No runtime source changes. Existing paired benchmark workflows retain their independent references and workload validation. |
| Protect downloadable CI binaries from unnoticed corruption | **PASS** | `tools/artifact_checksums.py` writes deterministic SHA-256 entries for the explicitly named executables. Build and post-download verification passed on Ubuntu, Windows x64, macOS, and Windows ARM64 in CI run `49787738053` (PR #6 head `431e1b2`). The Windows filename condition now handles `RUNNER_OS` values beginning with `Windows`; verification hashes downloaded bytes before functional smoke tests. Earlier Windows run `49787239503` exposed that the script was looking for `drakey` instead of `drakey.exe`; the platform check was corrected. |
| Unit-test checksum behavior | **PASS (local and CI test matrix)** | `python3 -m unittest tools/test_artifact_checksums.py -v`: all 5 tests passed locally and in the root CI test step on Ubuntu, Windows x64, macOS, and Windows ARM64 in run `49787738053`. |
| Validate workflow on all supported platforms and run full Rust CI | **PASS** | Run `49787738053` passed workspace tests, cross-target checks, four native artifact builds, and four post-download checksum + functional verification jobs. Settings CLI passed Ubuntu/Windows/macOS in run `49787738071`; fmt `49787738046`, deny `49787738056`, fuzz `49787727268`, and all benchmark jobs in `49787726886` passed. Local Rust tools remain unavailable; successful CI is the Rust validation evidence. |
| Merge gate and time constraint | **BLOCKED** | PR #6 is open and reports `CLEAN`, but `reviewDecision` has no maintainer approval. The user explicitly set the merge time gate; this work does not merge or close the PR. |
| Establish post-change performance comparison | **PASS (measurement; no gain claimed)** | Independent `paired-merge-readiness-baseline` job compared exact frozen SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` with candidate `431e1b211327cf92929e983b1d54fcb1c57c8fd3` in run `49787726886`. Five interleaved samples used the same workload and checksum. Latest medians: p50 0.090→0.090 µs, p99 0.160→0.160 µs, total 152.848→152.410 ms. Earlier exact-start runs varied substantially in absolute timings; no runtime source changed, so no speedup is attributed to the patch. All per-run values are kept separate below. |
| Automated code-review findings | **N/A (optional; no unresolved threads)** | GitHub reports zero unresolved review threads on PR #6. The CodeRabbit check is `skipping`; no new third-party findings were returned for this round. Historical review comments are from earlier commits and their actionable findings were addressed/outdated. |
| Production GA | **BLOCKED** | Native input-method adapters, signed distribution, real-host/human validation, and product-owner decisions remain external gates. CI binaries are not release packages. |

## Benchmark signal (separate references; not pooled)

The implementation changes no runtime code. The exact frozen-start comparison is the primary result; the
other independently frozen references below are auxiliary signals and are not mixed with it.

### Exact frozen-start comparison

Run [`49787726886`](https://github.com/coderunknow/Drakey/actions/runs/49787726886), check `153387043951`,
compared the exact frozen start SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` with candidate
`431e1b211327cf92929e983b1d54fcb1c57c8fd3`: release build, same `ubuntu-latest` runner, 20,000 iterations,
five interleaved pairs, Telex, exactly 1,100,000 keys and checksum 1,560,000 on every sample.

| Metric | Baseline median / stdev / best | Candidate median / stdev / best | Signal |
|---|---:|---:|---|
| p50 (µs) | 0.090 / 0.001 / 0.090 | 0.090 / 0.000 / 0.090 | No median change |
| p99 (µs) | 0.160 / 0.000 / 0.160 | 0.160 / 0.007 / 0.151 | No median change; one best sample lower |
| total (ms) | 152.848 / 0.573 / 152.273 | 152.410 / 0.675 / 151.826 | Candidate median 0.438 ms lower |
| behavior checksum | 1,560,000 | 1,560,000 | Exact match |

Earlier independent exact-start sessions also used five interleaved pairs but are not pooled. Run
[`49785967491`](https://github.com/coderunknow/Drakey/actions/runs/49785967491), check `153380978563`,
(candidate `8bdcbba35719ad09adb134810937dc815b403219`) reported p50 0.080→0.071 µs, p99
0.120→0.120 µs, total 118.347→117.184 ms. Run
[`49785413740`](https://github.com/coderunknow/Drakey/actions/runs/49785413740), check `153379058644`,
(candidate `e4e8c4cc1bdb82f23d3b3b9d8a034de9d45a18da`) reported p50 0.096→0.096 µs, p99
0.157→0.157 µs, total 145.610→145.744 ms. The large baseline-side absolute timing shifts between sessions,
without runtime source changes, show that cross-run samples cannot be treated as interchangeable. No results
are pooled and no speedup is attributed to the patch. These are portable engine measures, not TSF/host-app
latency.

### Other frozen references (kept separate)

The current-head benchmark workflow run `49783234276` measured earlier candidate `7ab37df828c15e192ad5b13be11067a0cd8ec3ab`
against its own separately frozen references. Each five-pair comparison validated the fixed Telex workload
(1,100,000 keys, checksum 1,560,000); these populations must not be pooled with each other or with the exact
start-SHA comparison.

| Separate comparison | Metric | Baseline median / stdev / best | Candidate median / stdev / best | Signal |
|---|---|---:|---:|---|
| Windows-TSF round reference `509a23d3a799f80d015008e5b18077fa6914fab2` | p50 (µs) | 0.095 / 0.001 / 0.094 | 0.096 / 0.000 / 0.095 | Slightly worse candidate median |
| Same comparison | p99 (µs) | 0.158 / 0.016 / 0.155 | 0.157 / 0.001 / 0.156 | 0.001 µs lower median; best slightly worse |
| Same comparison | total (ms) | 145.267 / 2.404 / 144.100 | 146.370 / 0.708 / 145.598 | Candidate median slower |
| Fresh-baseline reference `377c4d38bd8a5eda857f1b00fb0ecff2bf931292` | p50 (µs) | 0.088 / 0.000 / 0.088 | 0.087 / 0.001 / 0.086 | Small nominal candidate improvement |
| Same comparison | p99 (µs) | 0.146 / 0.001 / 0.145 | 0.145 / 0.013 / 0.144 | Small nominal improvement, higher candidate variance |
| Same comparison | total (ms) | 131.143 / 0.391 / 130.681 | 130.347 / 1.839 / 130.073 | Small nominal improvement, higher candidate variance |

The fresh-baseline candidate in run `49783234276` had a visible first-repetition p99 of 0.175 µs and total
of 134.372 ms; other samples were lower. This is retained as a noise signal, not discarded. A second run,
`49784489748`, measured final code head `1379285f9c2bfd9e9df4df06e0a30d64c8814cee` against the same two
separate references, but at a different runner-speed regime:

| Separate comparison in run `49784489748` | Metric | Baseline median / stdev / best | Candidate median / stdev / best | Signal |
|---|---|---:|---:|---|
| Windows-TSF reference `509a23d3a799f80d015008e5b18077fa6914fab2` | p50 (µs) | 0.122 / 0.000 / 0.122 | 0.123 / 0.000 / 0.123 | Candidate median worse |
| Same comparison | p99 (µs) | 0.203 / 0.005 / 0.202 | 0.204 / 0.002 / 0.203 | Candidate median slightly worse |
| Same comparison | total (ms) | 180.707 / 0.842 / 180.116 | 183.088 / 0.517 / 182.316 | Candidate median slower |
| Fresh-baseline reference `377c4d38bd8a5eda857f1b00fb0ecff2bf931292` | p50 (µs) | 0.120 / 0.001 / 0.120 | 0.120 / 0.000 / 0.120 | No median change |
| Same comparison | p99 (µs) | 0.220 / 0.010 / 0.210 | 0.210 / 0.032 / 0.201 | Lower median but much higher candidate spread |
| Same comparison | total (ms) | 201.117 / 3.062 / 197.405 | 197.038 / 2.851 / 195.557 | Lower candidate median |

The final-head fresh-baseline candidate's second repetition reported p99 0.280 µs and total 202.919 ms;
this outlier remains part of the stated sample and is not removed. These runs are separately recorded, not
pooled. Runner-side latency moved substantially between runs, reinforcing that cross-run values are not
interchangeable. Neither auxiliary reference is the exact frozen start SHA for this round; the exact frozen-SHA
comparison is recorded separately above, and no speedup is inferred from the auxiliary measurements.

## Scope and limits

The checksum manifest covers the executable bytes, not signing, provenance attestations, or reproducible builds.
The build metadata manifest remains separate. Unix executable permissions are restored after artifact download,
then functional smoke tests run. This integrity check detects accidental or uncoordinated byte changes; it is
not a substitute for cryptographic signing or a trusted release pipeline.
