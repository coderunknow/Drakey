# Windows TSF implementation-round A/B baseline (2026-12-16 UTC)

## Frozen source and purpose

- **Exact baseline SHA:** `83e57e9e2069631a10963214c885b470f1754419` (PR #6 head before this implementation round).
- **Freeze reference:** `bench/windows-tsf-round-baseline.sha`. This is separate from the project baseline, the earlier audit baseline, and the prior fresh baseline; none is overwritten or mixed into this round.
- The current source tree was verified byte-for-byte against this commit before starting this round. Only benchmark instrumentation and this record are allowed before the calibration comparison; no product or adapter implementation is included in the baseline setup.

## Benchmark configuration

- Same GitHub-hosted `ubuntu-latest` runner builds and measures both commits; baseline runs first in each pair and they are interleaved.
- Release build of the `drakey` CLI from each tree; `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`, runner-provided stable Rust (compiler patch version not pinned).
- Exact command: `drakey bench --iters 20000 --json`; five pairs; default Telex options and the fixed corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- Record each repetition, p50/p99/total, sample standard deviation, best value per metric, and checksum. Lower is better for p50, p99, and total; checksum must match and is a behavior canary, not a performance score.
- Workflow job: `paired A/B vs Windows TSF round baseline (ubuntu, release)`. Its first run is a calibration of the harness against the pre-work source, not a product speedup claim. Future changes in this round compare to the same exact SHA.

## Calibration result

- **Calibration candidate:** `a5e0c56489d74e9fc6373a4f2a1fc463839f6d02` (only benchmark workflow and this baseline record were added; product sources match the frozen baseline).
- **GitHub Actions run:** [49752041494](https://github.com/coderunknow/Drakey/actions/runs/49752041494), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check run `153265571628`, PASS.
- Five interleaved pairs; behavior checksum `1,560,000` on every sample.

| Metric | Baseline median | Calibration candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.090 | 0.090 | 0.001 | 0.004 | 0.090 | 0.090 |
| p99 (µs) | 0.160 | 0.160 | 0.008 | 0.026 | 0.151 | 0.160 |
| total (ms) | 152.718 | 152.664 | 1.062 | 2.622 | 151.488 | 152.013 |

The candidate total median is 0.054 ms lower (about 0.04%), with higher variation; p50 and p99 medians are unchanged. This is calibration noise, not an engine improvement. The checksum matches. Full per-repetition values, including p90 and max, are in the check annotations for run 49752041494 (check 153265571628). The comparison environment and workload are deliberately unchanged for future adapter-round candidates.
