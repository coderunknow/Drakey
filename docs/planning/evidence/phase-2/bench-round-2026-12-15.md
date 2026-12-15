# Fresh-run benchmark baseline (2026-12-15 UTC)

## Frozen source and benchmark configuration

- **Baseline source SHA:** `377c4d38bd8a5eda857f1b00fb0ecff2bf931292` (`Fix HTTP line parser error type`).
- **Baseline record commit:** the next commit updates `bench/fresh-baseline.sha` to this SHA. Product changes start only after that record is pushed.
- **Calibration run:** GitHub Actions run [49549358749](https://github.com/coderunknow/Drakey/actions/runs/49549358749), job `paired A/B vs fresh frozen baseline (ubuntu, release)`, job id `152559089866`.
- **Comparison in that run:** prior frozen source `e414b68f40e7aee3689591dc986e901dc72f7b1b` versus source `377c4d38bd8a5eda857f1b00fb0ecff2bf931292`. It is a paired calibration; it is not evidence that the HTTP parsing work improves engine performance.
- GitHub-hosted `ubuntu-latest`; both release binaries built in the same job with `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`, using the runner's Rust stable toolchain (workflow does not pin an exact compiler build).
- Command: `drakey bench --iters 20000 --json`; five interleaved pairs, baseline first in every pair.
- Harness workload: default Telex options; a fresh engine per iteration; fixed corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- Checksum: `1,560,000` on both sides in all five pairs.

## Raw calibration values

Times as emitted in GitHub check annotations; p50/p99 are microseconds and total is milliseconds.

| Rep | Prior baseline p50 | Frozen candidate p50 | Prior baseline p99 | Frozen candidate p99 | Prior baseline total | Frozen candidate total | Checksum |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.090 | 0.091 | 0.160 | 0.160 | 152.853 | 153.070 | 1,560,000 |
| 2 | 0.090 | 0.091 | 0.170 | 0.151 | 153.681 | 152.284 | 1,560,000 |
| 3 | 0.090 | 0.091 | 0.160 | 0.171 | 151.825 | 154.554 | 1,560,000 |
| 4 | 0.091 | 0.100 | 0.180 | 0.180 | 154.555 | 157.999 | 1,560,000 |
| 5 | 0.091 | 0.100 | 0.181 | 0.171 | 156.551 | 155.777 | 1,560,000 |

| Metric | Prior SHA `e414b68` median | Frozen SHA `377c4d3` median | Prior best (minimum) | Frozen best (minimum) |
|---|---:|---:|---:|---:|
| p50 (µs; lower is better) | 0.090 | 0.091 | 0.090 | 0.091 |
| p99 (µs; lower is better) | 0.170 | 0.171 | 0.160 | 0.151 |
| total (ms; lower is better) | 153.681 | 154.554 | 151.825 | 152.284 |

The five-repetition medians are the primary comparison; the minimums are supplementary and noisy. p50 and total are marginally higher for the frozen source; the p99 median differs by 0.001 µs and overlaps the observed spread. No performance gain is claimed. The benchmark is an engine/CLI microbenchmark and does not represent text-service latency in a host application.

## Acceptance baseline for subsequent A/B runs

After `bench/fresh-baseline.sha` points to the exact frozen SHA above, all subsequent A/B runs must use the same runner class, release build, compiler flags, fixed workload, 20,000 iterations, and five baseline-first interleaved repetitions. Each run must report all repetitions and matching checksums. Changes to the harness/workload require a separately labelled comparison, never a mixed result.
