# Fresh implementation-round A/B baseline (2026-12-16 UTC)

## Frozen source and purpose

- **Exact required baseline SHA:** `509a23d3a799f80d015008e5b18077fa6914fab2`, the clean local start SHA recorded at the beginning of this fresh run and the branch base.
- **Freeze reference:** `bench/windows-tsf-round-baseline.sha`. It is separate from the project baseline (`bench/baseline.sha`), prior audit baseline (`bench/audit-baseline.sha`), and prior fresh baseline (`bench/fresh-baseline.sha`).
- The baseline commit contains the portable code at the start of this run. The comparison is not a cherry-pick: the complete baseline tree and complete candidate tree are built from their exact commits and measured on the same runner.
- Important sequencing caveat: the initial workspace contained uncommitted prior-run changes and the remote branch was subsequently found at `83e57e9`. A first calibration against `83e57e9` ran before this exact `509a23d` ref was corrected. That earlier calibration is retained in the historical run record below but is **superseded**; do not use its numbers as this round's baseline. The `83e57e9` comparison did not satisfy the requested exact start-SHA baseline.

## Benchmark configuration

- Same GitHub-hosted `ubuntu-latest` runner builds and measures both commits; baseline runs first in each pair and they are interleaved.
- Release build of the `drakey` CLI from each tree; `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`, runner-provided stable Rust (compiler patch version not pinned).
- Exact command: `drakey bench --iters 20000 --json`; five pairs; default Telex options and the fixed corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- Record each repetition, p50/p99/total, sample standard deviation, best value per metric, and checksum. Lower is better for p50, p99, and total; checksum must match and is a behavior canary, not a performance score.
- Workflow job: `paired A/B vs Windows TSF round baseline (ubuntu, release)`. This measures portable engine processing, not Windows TSF event-delivery latency.

## Exact-SHA baseline run

- **Candidate:** `ee9cf1406d487a599e13236307d00cd378c5e682`.
- **GitHub Actions run:** [49754026232](https://github.com/coderunknow/Drakey/actions/runs/49754026232), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check run `153272209373`, PASS.
- Five interleaved pairs; all samples used 1.1 million keys; behavior checksum `1,560,000` on all samples.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.080 | 0.080 | 0.000 | 0.004 | 0.080 | 0.080 |
| p99 (µs) | 0.130 | 0.130 | 0.004 | 0.005 | 0.121 | 0.121 |
| total (ms) | 124.698 | 124.472 | 1.108 | 3.505 | 123.559 | 123.616 |

Interpretation: p50 and p99 medians are unchanged. Candidate total median is -0.226 ms (-0.18%), but candidate variation is substantially larger and includes a high maximum outlier; this is not a demonstrated optimization. The checksum matches. This does not measure Windows TSF delivery or host-app latency. Per-repetition p90 and max values are in the check annotations for run 49754026232, check `153272209373`.

## Superseded calibration against remote PR head

The earlier calibration ran in [workflow run 49752041494](https://github.com/coderunknow/Drakey/actions/runs/49752041494), check `153265571628`, with baseline `83e57e9e2069631a10963214c885b470f1754419` and candidate `a5e0c56489d74e9fc6373a4f2a1fc463839f6d02`. It produced matching checksum `1,560,000`; p50 medians `0.090 → 0.090 µs`, p99 medians `0.160 → 0.160 µs`, total medians `152.718 → 152.664 ms`. This calibration was low-noise but used the wrong frozen source SHA for the fresh-run requirement; it is retained only for auditability and is not accepted as the round baseline.
