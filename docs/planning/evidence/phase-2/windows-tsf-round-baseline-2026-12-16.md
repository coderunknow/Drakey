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

## Result

Pending the first baseline-calibration workflow run. Do not begin the Windows adapter implementation or claim an A/B result until its measurements are available and recorded here.
