# Evidence — paired A/B benchmark

**Date:** 2026-12-13 · **Branch:** `arena/c685f0bc-drakey` · **Runner:** GitHub Actions
`ubuntu-latest` (release build)

## Method

The benchmark is a **paired** measurement: the frozen baseline commit and the candidate commit are
built on the same runner and measured alternately, so a drift of the shared machine cannot look like
an improvement.

| Setting | Value |
|---|---|
| Baseline commit | `20676f9c334090794876e6dd30a4caa4b7bbdaf4` for the runs below (`49124967217`, `49122243569`); the current frozen baseline is `62d25d7c488058509e7f34173945ee37fa346802` (`bench/baseline.sha`), used by the CI paired run from `ffdd5e9` on |
| Harness | `drakey bench --iters 20000 --json` (unchanged between the two trees) |
| Iterations per run | 20 000 |
| Repetitions | 5, interleaved baseline/candidate on the same runner |
| Profile | `--release` |
| Runner | `ubuntu-latest` |

The harness prints a `checksum` that is the sum of the lengths of every replacement the engine
produced. The checksum is a behaviour canary: **it must not change** unless the rendered text
changes on purpose. It was `1560000` for the baseline and `1560000` for every candidate below, so the
numbers compare engines that produce the same text.

Lower is better for all three metrics, so the **best** value of the five repetitions is the one
reported (minimum p50, minimum p99, minimum total).

## Result

Run `49124967217` (candidate `37bc985`), same runner, interleaved:

| Repetition | Baseline p50 (µs) | Candidate p50 (µs) | Baseline p99 (µs) | Candidate p99 (µs) | Baseline total (ms) | Candidate total (ms) | Checksum |
|---|---|---|---|---|---|---|---|
| 1 | 0.261 | 0.110 | 0.711 | 0.190 | 387.417 | 173.424 | 1 560 000 → 1 560 000 |
| 2 | 0.251 | 0.110 | 0.691 | 0.181 | 384.351 | 173.886 | 1 560 000 → 1 560 000 |
| 3 | 0.261 | 0.110 | 0.691 | 0.190 | 384.541 | 174.853 | 1 560 000 → 1 560 000 |
| 4 | 0.261 | 0.101 | 0.691 | 0.190 | 387.022 | 173.895 | 1 560 000 → 1 560 000 |
| 5 | 0.261 | 0.110 | 0.702 | 0.181 | 387.833 | 173.583 | 1 560 000 → 1 560 000 |
| **Best** | **0.251** | **0.101** | **0.691** | **0.181** | **384.351** | **173.424** | unchanged |

Against the baseline the candidate is 2.5× faster at the median, 3.8× faster at the 99th percentile
and needs 45 % of the wall-clock time for the same work.

The earlier pairing (run `49122243569`, candidate before the engine work) measured the baseline at
p50 0.261 µs, p99 0.691 µs, total 384.970 ms with the same checksum — the baseline numbers above
reproduce, so the two runs are comparable.

## Why it is faster

The engine keeps the composed word in memory and updates it incrementally, instead of replaying the
whole raw history on every keystroke. The work per keystroke no longer grows with the length of the
word, and a token is bounded at 32 raw keys.

## Caveats

- The measurement is a **micro**-benchmark of the engine only: no adapter, no text field, no
  rendering. It says nothing about end-to-end latency in an application.
- The runner is shared GitHub hardware. The pairing removes the drift between the two sides of one
  comparison; it does not make the absolute numbers portable to other machines.
- The harness (`crates/drakey-cli/src/main.rs::cmd_bench`) is frozen between the two trees. If it
  changes, the two sides are no longer comparable and the run must be repeated.

## Reproduction

```bash
# The workflow does this automatically on every push; it also publishes the
# numbers as check annotations and as a sticky comment on the pull request.
gh run list --workflow bench.yml
```

`bench/baseline.sha` holds the baseline SHA; the workflow checks out both trees, builds both in
release mode and interleaves five repetitions of each.
