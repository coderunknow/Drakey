# Fresh implementation-round A/B baseline (2026-12-16 UTC)

## Frozen source and purpose

- **Exact required baseline SHA:** `509a23d3a799f80d015008e5b18077fa6914fab2`, the clean local start SHA recorded at the beginning of this fresh run and the branch base.
- **Freeze reference:** `bench/windows-tsf-round-baseline.sha`. It is separate from the project baseline (`bench/baseline.sha`), prior audit baseline (`bench/audit-baseline.sha`), and prior fresh baseline (`bench/fresh-baseline.sha`).
- The baseline commit contains the portable code at the start of this run. The comparison is not a cherry-pick: the complete baseline tree and complete candidate tree are built from their exact commits and measured on the same runner.
- Important sequencing caveat: the initial workspace contained uncommitted prior-run changes and the remote branch was subsequently found at `83e57e9`. A first calibration against `83e57e9` ran before this exact `509a23d` ref was corrected. The requested freeze-before-implementation order was therefore **not met**: the exact-`509a23d` paired run happened after implementation-round changes had started. It remains a valid like-for-like source comparison against the requested starting SHA, but it cannot prove a prospective pre-change freeze. The earlier `83e57e9` calibration is retained below but is **superseded** and is not used as this round's baseline.

## Benchmark configuration

- Same GitHub-hosted `ubuntu-latest` runner builds and measures both commits; baseline runs first in each pair and they are interleaved.
- Release build of the `drakey` CLI from each tree; `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`, runner-provided stable Rust (compiler patch version not pinned).
- Exact command: `drakey bench 20000 --json` (legacy positional iteration syntax supported by both the frozen baseline and current CLI); five pairs; default Telex options and the fixed corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- The exact-SHA benchmark job asserts five samples per side, `method=telex`, `keys=1,100,000` (20,000 × 55 corpus characters), and the exact expected behavior checksum `1,560,000` before reporting metrics.
- Record each repetition, p50/p99/total, sample standard deviation, best value per metric, and checksum. Lower is better for p50, p99, and total; checksum must match and is a behavior canary, not a performance score.
- Workflow job: `paired A/B vs Windows TSF round baseline (ubuntu, release)`. This measures portable engine processing, not Windows TSF event-delivery latency.

## Exact-SHA baseline run

The initial `509a23d` comparison used `--iters` syntax against a baseline CLI predating that flag. Although that run happened to report 1,100,000 keys and the expected checksum, it is retained as calibration only because the baseline parser silently falls back to its default. The benchmark workflow was hardened to pass the common positional iteration argument supported by both source trees and reject sample-count, method, key-count, and checksum mismatches.

- **Accepted candidate:** `a61469688016e4800ad430cee4aac97387da8c49`.
- **GitHub Actions run:** [49754982746](https://github.com/coderunknow/Drakey/actions/runs/49754982746), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check `153275447832`, PASS.
- Five interleaved pairs; all samples explicitly asserted Telex, 1,100,000 keys, and matching behavior checksum `1,560,000`.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.090 | 0.091 | 0.000 | 0.005 | 0.090 | 0.090 |
| p99 (µs) | 0.160 | 0.160 | 0.025 | 0.023 | 0.150 | 0.160 |
| total (ms) | 152.291 | 152.936 | 2.541 | 7.648 | 151.048 | 152.149 |

Interpretation: p99 median is unchanged; p50 shifts by +0.001 µs and total median by +0.645 ms (+0.42%). Candidate total variation is higher. This is not a demonstrated optimization or regression and does not measure Windows TSF delivery or host-app latency. Per-repetition p90/max values are in the check annotations for run 49754982746, check `153275447832`.

## Repeated exact-SHA comparison

The same hardened workflow ran again against the same frozen `509a23d` source and candidate `888d9ca` (no engine changes relative to the first accepted run; this candidate includes further benchmark assertions and documentation). This is reported alongside—not instead of—the first accepted run to avoid selecting only the more favorable result.

- **Run:** [49756269455](https://github.com/coderunknow/Drakey/actions/runs/49756269455), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check `153279752239`, PASS.
- Five interleaved pairs; asserted Telex, 1,100,000 keys, exact checksum `1,560,000`.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.080 | 0.080 | 0.000 | 0.000 | 0.080 | 0.080 |
| p99 (µs) | 0.150 | 0.130 | 0.000 | 0.008 | 0.150 | 0.121 |
| total (ms) | 134.927 | 126.629 | 2.161 | 5.281 | 133.419 | 125.606 |

This repeat differs materially from the first accepted run (including both sides' p50 and p99 environment levels), so runner/session variation is evident. Although this run's candidate medians are lower, the two results do not support a stable performance-improvement claim. The engine's p50 remains effectively flat in each run, behavior checksums match the fixed expected value, and none of these runs measures Windows TSF or host-app latency.

## Third exact-SHA repeat

A further paired run on candidate `c712755` used the same fixed command, workload assertions, runner class, and exact frozen source. The engine itself remained unchanged; the intervening commit expanded the C ABI runtime smoke test.

- **Run:** [49757461256](https://github.com/coderunknow/Drakey/actions/runs/49757461256), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check `153283740380`, PASS.
- Five interleaved pairs; Telex, 1,100,000 keys, and the fixed `1,560,000` checksum asserted.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.090 | 0.090 | 0.000 | 0.000 | 0.090 | 0.090 |
| p99 (µs) | 0.160 | 0.160 | 0.005 | 0.023 | 0.151 | 0.160 |
| total (ms) | 153.068 | 152.515 | 0.711 | 2.477 | 152.288 | 152.029 |

The third run again has unchanged p50/p99 medians and a small total-median difference (-0.553 ms, -0.36%) with higher candidate variation.

## Fourth exact-SHA repeat

The final code/documentation head `6e535fd` was measured with the same command and workload validation; there were no engine changes after the previous repeat.

- **Run:** [49759164270](https://github.com/coderunknow/Drakey/actions/runs/49759164270), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check `153289448764`, PASS.
- Five interleaved pairs; Telex, 1,100,000 keys, exact checksum `1,560,000`.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.121 | 0.130 | 0.008 | 0.005 | 0.121 | 0.121 |
| p99 (µs) | 0.210 | 0.211 | 0.008 | 0.004 | 0.201 | 0.210 |
| total (ms) | 196.507 | 196.796 | 4.856 | 1.186 | 195.012 | 195.466 |

This run shows a small candidate slowdown across the medians (p50 +0.009 µs, p99 +0.001 µs, total +0.289 ms / +0.15%), while the previous runs moved in different directions and runner-level timing varied materially.

## Fifth exact-SHA repeat

The CI artifact addition changes workflows and documentation only; the engine and CLI source were unchanged. The paired benchmark workflow nevertheless repeated the comparison against the frozen exact start SHA.

- **Run:** [49766064686](https://github.com/coderunknow/Drakey/actions/runs/49766064686), job `paired A/B vs Windows TSF round baseline (ubuntu, release)`, check `153312686333`, PASS.
- **Candidate:** `60df4e1a3c86140a4438dd3753a48e5730de80f6`; five interleaved pairs; Telex, 1,100,000 keys, exact checksum `1,560,000`.

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.121 | 0.121 | 0.005 | 0.005 | 0.121 | 0.121 |
| p99 (µs) | 0.210 | 0.210 | 0.008 | 0.046 | 0.201 | 0.201 |
| total (ms) | 195.911 | 196.137 | 0.796 | 3.645 | 194.483 | 194.739 |

As with the earlier repeats, these timings do not show a stable engine performance gain, and none measure Windows TSF delivery or host-app latency. The CI-artifact task has no engine-performance acceptance target; this repeat is retained for completeness, not as an optimization claim.

## Superseded calibration against remote PR head

The earlier calibration ran in [workflow run 49752041494](https://github.com/coderunknow/Drakey/actions/runs/49752041494), check `153265571628`, with baseline `83e57e9e2069631a10963214c885b470f1754419` and candidate `a5e0c56489d74e9fc6373a4f2a1fc463839f6d02`. It produced matching checksum `1,560,000`; p50 medians `0.090 → 0.090 µs`, p99 medians `0.160 → 0.160 µs`, total medians `152.718 → 152.664 ms`. This calibration was low-noise but used the wrong frozen source SHA for the fresh-run requirement; it is retained only for auditability and is not accepted as the round baseline.
