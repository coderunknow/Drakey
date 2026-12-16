# Merge-readiness round: frozen pre-change benchmark

**Round starts from:** `83970b0965c8da1a36650d3041c0f1cbc96ef1aa` on `arena/0976fe44-drakey` (PR #6).
The local worktree was reconciled without discarding changes: all staged/tracked content plus the 15
locally untracked files were byte-identical to the remote PR head before the branch/index were fast-forwarded.
No implementation changes for this round have been made before this freeze.

## Benchmark configuration

- Exact frozen baseline reference: `bench/merge-readiness-round-baseline-2026-12-16.sha`.
- Pre-change measurement: [run 49768620707](https://github.com/coderunknow/Drakey/actions/runs/49768620707),
  check `153321353728`; accepted paired job `paired A/B vs Windows TSF round baseline (ubuntu, release)`.
- Same GitHub-hosted `ubuntu-latest` runner builds and measures baseline and candidate in interleaved order;
  release profile; stable Rust supplied by runner (not patch-pinned); `RUSTFLAGS=-D warnings`;
  `CARGO_TERM_COLOR=never`.
- Command: `drakey bench --iters 20000 --json`; five pairs; fixed Telex corpus; each sample validated as
  Telex, 1,100,000 keys, exact checksum `1,560,000`.
- The run compared the frozen round reference `509a23d3a799f80d015008e5b18077fa6914fab2` to exact
  starting candidate `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`. Candidate-side values are the baseline for
  this round. They are portable engine numbers only; no Windows TSF delivery or host-app latency is measured.

## Frozen starting metrics

All latency metrics are lower-is-better. These are the candidate-side values from the cited five-pair run;
no per-metric selection across runs is used.

| Metric | Median | Sample stdev | Best observed |
|---|---:|---:|---:|
| p50 (µs) | 0.094 | 0.006 | 0.087 |
| p99 (µs) | 0.169 | 0.022 | 0.146 |
| total (ms) | 146.717 | 10.125 | 129.763 |
| behavior checksum | 1,560,000 | N/A | Exact-match canary |

The benchmark result is noisy relative to prior runner sessions (the paired baseline side also shifted),
so these figures freeze a comparison point but do not establish a speedup. Any later performance statement
must use the same baseline SHA, command, runner class, workload, and correctness assertions; otherwise mark
performance as N/A with a reason.

## Round acceptance focus

The task focuses on merge readiness and practical improvements to CI/artifact integrity and CLI usability.
No performance change is expected from these changes; optimization claims are **N/A** unless runtime code
changes and a comparable paired run supports them. GA remains separately gated by real adapters, signing,
application/human validation, and owner decisions.
