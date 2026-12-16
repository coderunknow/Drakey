# Merge-readiness implementation round: CI binary integrity

**Frozen pre-change benchmark:** `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`, recorded in
`bench/merge-readiness-round-baseline-2026-12-16.sha`. Benchmark configuration and verified starting values
are in `merge-readiness-round-2026-12-16.md`. This implementation round does not change product runtime code.

## Acceptance and evidence

| Requirement | Status | Implementation / test / evidence |
|---|---|---|
| Freeze exact benchmark baseline before implementation | **PASS** | Exact SHA and five-pair candidate metrics are documented in the linked baseline record. |
| Preserve correctness and benchmark comparability | **PASS** | No runtime source changes. Existing paired benchmark workflows retain their independent references and workload validation. |
| Protect downloadable CI binaries from unnoticed corruption | **BLOCKED pending rerun** | `tools/artifact_checksums.py` creates a deterministic SHA-256 manifest for the two explicitly named executables. Native artifact build and download-verification jobs generate and validate it before execution. The verifier rejects altered binaries, missing/extra entries, unsafe filenames, and symlinked binaries. Ubuntu/macOS build stages passed in runs `49783245080`, `49784489656`, and `49785967420`. Windows x64/ARM64 failed in the checksum write in run `49785967420`; the emitted error was `not a regular artifact file: drakey`, indicating the helper could not resolve the staged executable as a regular file. The new attempt normalizes the Windows staging path with `cygpath -w`, reports the full path/state on helper errors, and annotates captured stderr; CI is pending. |
| Unit-test checksum behavior | **PASS (local and CI test matrix)** | `python3 -m unittest tools/test_artifact_checksums.py -v`: 5 tests passed locally. The same root test step passed on Ubuntu, Windows x64, macOS, and Windows ARM64 in run `49783245080`; platform artifact packaging remains independently pending. |
| Validate workflow on all supported platforms and run full Rust CI | **BLOCKED pending artifact rerun** | `cargo`/`rustc` are not installed locally. Rust tests and cross-target checks passed on all four runners in runs `49783245080` and `49785413668`, but both Windows native artifact build steps failed before upload; see above. The retry must validate build and download verification on Ubuntu, Windows x64, macOS, and Windows ARM64. |
| Establish post-change performance comparison | **PASS (measurement; no gain claimed)** | New independent `paired-merge-readiness-baseline` job compared exact frozen SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` with final candidate `8bdcbba35719ad09adb134810937dc815b403219` in run `49785967491`. Five interleaved samples used the same workload and checksum. That run's medians were p50 0.080→0.071 µs, p99 0.120→0.120 µs, total 118.347→117.184 ms. A prior run on candidate `e4e8c4cc1bdb82f23d3b3b9d8a034de9d45a18da` had p50/p99 unchanged and total 0.134 ms slower. Large differences in runner-side absolute timings and no runtime code changes mean no speedup is claimed; per-run results remain separate below. |
| Automated code-review findings | **BLOCKED / optional** | CodeRabbit review is optional for this task and automated review quota/availability has been unreliable; no new review of this implementation is recorded. Existing historical review comments refer to earlier commits, not these changes. |
| Production GA | **BLOCKED** | Native input-method adapters, signed distribution, real-host/human validation, and product-owner decisions remain external gates. CI binaries are not release packages. |

## Benchmark signal (separate references; not pooled)

The implementation changes no runtime code. The exact frozen-start comparison is the primary result; the
other independently frozen references below are auxiliary signals and are not mixed with it.

### Exact frozen-start comparison

Run [`49785967491`](https://github.com/coderunknow/Drakey/actions/runs/49785967491), check `153380978563`,
compared the exact frozen start SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` with candidate
`8bdcbba35719ad09adb134810937dc815b403219`: release build, same `ubuntu-latest` runner, 20,000 iterations,
five interleaved pairs, Telex, exactly 1,100,000 keys and checksum 1,560,000 on every sample.

| Metric | Baseline median / stdev / best | Candidate median / stdev / best | Signal |
|---|---:|---:|---|
| p50 (µs) | 0.080 / 0.000 / 0.080 | 0.071 / 0.004 / 0.070 | Lower candidate median, candidate spread higher |
| p99 (µs) | 0.120 / 0.019 / 0.120 | 0.120 / 0.000 / 0.120 | No median change |
| total (ms) | 118.347 / 1.991 / 118.088 | 117.184 / 0.746 / 116.987 | Lower candidate median |
| behavior checksum | 1,560,000 | 1,560,000 | Exact match |

A prior separate exact-start run, [`49785413740`](https://github.com/coderunknow/Drakey/actions/runs/49785413740),
check `153379058644`, compared baseline SHA `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` to candidate
`e4e8c4cc1bdb82f23d3b3b9d8a034de9d45a18da` under the same declared workload. It reported p50
0.096→0.096 µs (stdev 0.001→0.000; best 0.095→0.095), p99 0.157→0.157 µs (0.002→0.001; best
0.156→0.157), and total 145.610→145.744 ms (0.930→0.396; best 144.681→145.319). No results from
these sessions are pooled. Since runtime code did not change and the baseline-side absolute timings shifted
substantially between runs, the lower latest p50/total is not attributed to the patch. This is not evidence of
TSF/host-app latency.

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
this outlier remains part of the stated sample and is not removed. These two runs are separately recorded,
not pooled. Runner-side latency moved substantially between runs, reinforcing that cross-run values are not
interchangeable. Neither reference is the exact frozen start SHA for this round, and no net improvement is
asserted. The exact frozen-SHA post-change comparison is being added as an independent CI job; it is still
pending and must not be inferred from these reference runs.

## Scope and limits

The checksum manifest covers the executable bytes, not signing, provenance attestations, or reproducible builds.
The build metadata manifest remains separate. Unix executable permissions are restored after artifact download,
then functional smoke tests run. This integrity check detects accidental or uncoordinated byte changes; it is
not a substitute for cryptographic signing or a trusted release pipeline.
