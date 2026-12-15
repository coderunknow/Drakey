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

## Candidate validation against the frozen baseline

- **Run:** [49555395541](https://github.com/coderunknow/Drakey/actions/runs/49555395541), job `paired A/B vs fresh frozen baseline (ubuntu, release)`, check run `152580471696`.
- **Candidate SHA:** `9a2ab7d42ffcfe4018c46818356eef7eaccbd9c8`.
- Same `ubuntu-latest` runner class, stable Rust toolchain, release build, `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`, Telex/default workload, 20,000 iterations, and five baseline-first interleaved repetitions as the calibration.
- Checksum remained `1,560,000` on both sides for all five pairs.

| Rep | Frozen `377c4d3` p50 µs | Candidate p50 µs | Frozen p99 µs | Candidate p99 µs | Frozen total ms | Candidate total ms | Checksum |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.100 | 0.096 | 0.167 | 0.163 | 149.070 | 144.697 | 1,560,000 |
| 2 | 0.100 | 0.096 | 0.168 | 0.165 | 149.309 | 153.744 | 1,560,000 |
| 3 | 0.100 | 0.098 | 0.166 | 0.196 | 148.870 | 150.049 | 1,560,000 |
| 4 | 0.100 | 0.097 | 0.165 | 0.178 | 148.124 | 148.603 | 1,560,000 |
| 5 | 0.101 | 0.098 | 0.176 | 0.194 | 151.925 | 149.774 | 1,560,000 |

| Metric (lower is better) | Frozen median | Candidate median | Frozen best (min) | Candidate best (min) | Frozen stdev | Candidate stdev |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.100 | 0.097 | 0.100 | 0.096 | 0.000 | 0.001 |
| p99 (µs) | 0.167 | 0.178 | 0.165 | 0.163 | 0.004 | 0.016 |
| total (ms) | 149.070 | 149.774 | 148.124 | 144.697 | 1.448 | 3.247 |

The median p50 is 0.003 µs lower, but median p99 is 0.011 µs higher and median total is 0.704 ms higher; candidate spread is also wider. Best-of-five values are supplemental and do not overturn the medians. No performance gain is claimed; the CLI/engine microbenchmark does not model host text-service latency.

## Separate comparison against the branch's pre-change source

This is a different comparison, not pooled with the frozen-baseline results above. Run `49555395541`, job `paired A/B vs pre-change`, compared `20676f9c334090794876e6dd30a4caa4b7bbdaf4` with candidate `9a2ab7d42ffcfe4018c46818356eef7eaccbd9c8`, under the same runner/build/workload/repetition conditions. All checksums matched at `1,560,000`.

| Rep | Pre-change p50 µs | Candidate p50 µs | Pre-change p99 µs | Candidate p99 µs | Pre-change total ms | Candidate total ms |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.261 | 0.120 | 0.701 | 0.201 | 388.677 | 192.651 |
| 2 | 0.261 | 0.121 | 0.692 | 0.211 | 388.621 | 194.758 |
| 3 | 0.271 | 0.120 | 0.721 | 0.201 | 396.717 | 192.225 |
| 4 | 0.260 | 0.120 | 0.691 | 0.201 | 385.951 | 192.955 |
| 5 | 0.261 | 0.120 | 0.702 | 0.201 | 390.152 | 193.488 |

The reported medians were p50 `0.261 → 0.120 µs`, p99 `0.701 → 0.201 µs`, and total `388.677 → 192.955 ms`; best/min values were p50 `0.260 → 0.120 µs`, p99 `0.691 → 0.201 µs`, and total `385.951 → 192.225 ms`. This large delta belongs to that separate source comparison and is not attributed to the current config/CI tranche; the frozen-baseline comparison above is the relevant no-regression check.

## Separate comparison against `bench/baseline.sha`

The ordinary paired job in the same run compared `62d25d7c488058509e7f34173945ee37fa346802` with candidate `9a2ab7d42ffcfe4018c46818356eef7eaccbd9c8`; this is another non-pooled comparison. The check annotation reported best p50 `0.12 → 0.12 µs`, best p99 `0.21 → 0.21 µs`, best total `186.881 → 194.185 ms`, with checksums `1,560,000` on both sides. It is not used as the acceptance comparison because the fresh baseline SHA above was explicitly frozen for this audit.
