# Audit-round A/B baseline (2026-12-15 UTC)

## Frozen source and purpose

- **Frozen baseline source SHA:** `82e619189ab5f31da16119c62a2a5a5c256da3eb` (`Record fresh CI evidence and diagnose settings audit`).
- **Run:** [49557042868](https://github.com/coderunknow/Drakey/actions/runs/49557042868), successful job `paired A/B vs fresh frozen baseline (ubuntu, release)`, check run `152586328317`.
- This is the exact PR head before this audit's implementation changes. `bench/audit-baseline.sha` freezes the SHA for subsequent audit-round comparisons; it does not change the project baseline (`bench/baseline.sha`) or the fresh production-readiness baseline (`bench/fresh-baseline.sha`).
- **Comparison recorded in the freeze run:** `377c4d38bd8a5eda857f1b00fb0ecff2bf931292` versus candidate `82e619189ab5f31da16119c62a2a5a5c256da3eb`. The candidate side is the audit baseline; the frozen 377 source is a different comparison and is not pooled with future audit-baseline results.

## Frozen benchmark configuration

- GitHub-hosted `ubuntu-latest`; both sources built and measured on the same runner.
- Release binaries; `RUSTFLAGS=-D warnings`; `CARGO_TERM_COLOR=never`; runner-provided stable Rust (the workflow does not pin an exact compiler patch version).
- Command: `drakey bench --iters 20000 --json`; five interleaved repetitions, baseline side first in each pair.
- Default Telex options. Each iteration creates a fresh engine and processes the fixed corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- Behavior checksum: `1,560,000` for both sides in all five repetitions.

## Raw candidate-side values frozen as the audit baseline

Values are transcribed from the successful run's per-repetition GitHub check annotations. p50/p99 are microseconds; total is milliseconds. Each row is distinct from the earlier comparison against the 377 source.

| Rep | p50 µs | p99 µs | total ms | checksum |
|---:|---:|---:|---:|---:|
| 1 | 0.093 | 0.156 | 142.944 | 1,560,000 |
| 2 | 0.092 | 0.155 | 142.499 | 1,560,000 |
| 3 | 0.093 | 0.155 | 142.637 | 1,560,000 |
| 4 | 0.095 | 0.198 | 149.677 | 1,560,000 |
| 5 | 0.095 | 0.183 | 147.649 | 1,560,000 |

| Metric (lower is better) | Median (primary) | Best/min (supplementary) | Sample stdev |
|---|---:|---:|---:|
| p50 (µs) | 0.093 | 0.092 | 0.001 |
| p99 (µs) | 0.156 | 0.155 | 0.020 |
| total (ms) | 142.944 | 142.499 | 3.351 |

The p99 and total values show higher run-to-run spread than p50. The minimums are recorded because the requested policy tracks best verified values, but are not the acceptance statistic and must not replace medians. The checksum is a behavior canary, not a performance measure. This is an engine/CLI microbenchmark, not adapter or host-app latency.

## Audit-round comparison protocol

Subsequent audit-round code changes use `bench/audit-baseline.sha`, the same runner class, build mode, flags, CLI workload, 20,000 iterations and five interleaved pairs. Report every repetition, median, sample standard deviation, minimum and checksum. Keep comparisons against the project baseline, the branch's original parent, and the fresh frozen baseline separate. Do not attribute a speedup to changes that the benchmark does not exercise.
