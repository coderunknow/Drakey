# Evidence: Phase 0 — reproducible CLI benchmark A/B

**Date:** 2026-12-13 UTC · **PR:** [#2](https://github.com/coderunknow/Drakey/pull/2) · **Candidate:** `2ae4f676f84bfa8de51ceb1a4c585c671f7282c3`

## Frozen baseline and reproducible configuration

- **Frozen pre-change commit:** `20676f9c334090794876e6dd30a4caa4b7bbdaf4` (green main CI run `49114017674`). It was fixed before implementation; the earlier baseline benchmark did not yield retrievable metrics, so these paired runs establish the baseline measurements retrospectively.
- **Immediately preceding valid commit:** `682738fee28d77d7945702a48662d21a34d918f6` (successful push and PR CI runs `49117943104` and `49117947846`).
- Candidate `2ae4f676f84bfa8de51ceb1a4c585c671f7282c3`; both baseline comparisons ran in each workflow run on the same `ubuntu-latest` runner, with the same stable Rust toolchain and release settings.
- Command per sample: `drakey bench --method telex --iters 20000 --json`; five paired trials per baseline comparison. The built-in corpus is `vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf`.
- Pair order alternates baseline→candidate / candidate→baseline by trial. Reported values are medians of five JSON summaries. `total_ms` is whole benchmark wall time; p50/p90/p99/max are per-key timings. Lower is better for all metrics. The CI job verifies each baseline/candidate checksum pair matches.
- Raw JSON and toolchain metadata are retained as GitHub artifacts for 90 days: [push-run artifact, run `49118343829`](https://github.com/coderunknow/Drakey/actions/runs/49118343829) and [PR-run artifact, run `49118349177`](https://github.com/coderunknow/Drakey/actions/runs/49118349177).

## Push-run results — `49118343829`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 346.799 | 347.146 | 1.0010 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.228 | 0.230 | 1.0088 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.497 | 0.495 | 0.9960 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.664 | 0.656 | 0.9880 |
| Frozen pre-change (`20676f9c`) | max_us | 42.642 | 32.713 | 0.7672 |
| Immediately previous (`682738fe`) | total_ms | 347.222 | 346.393 | 0.9976 |
| Immediately previous (`682738fe`) | p50_us | 0.230 | 0.230 | 1.0000 |
| Immediately previous (`682738fe`) | p90_us | 0.495 | 0.493 | 0.9960 |
| Immediately previous (`682738fe`) | p99_us | 0.656 | 0.656 | 1.0000 |
| Immediately previous (`682738fe`) | max_us | 34.838 | 30.374 | 0.8719 |

## Independent PR-event results — `49118349177`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 229.148 | 226.551 | 0.9887 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.150 | 0.141 | 0.9400 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.300 | 0.291 | 0.9700 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.391 | 0.381 | 0.9744 |
| Frozen pre-change (`20676f9c`) | max_us | 44.217 | 36.546 | 0.8265 |
| Immediately previous (`682738fe`) | total_ms | 224.800 | 227.108 | 1.0103 |
| Immediately previous (`682738fe`) | p50_us | 0.150 | 0.150 | 1.0000 |
| Immediately previous (`682738fe`) | p90_us | 0.291 | 0.291 | 1.0000 |
| Immediately previous (`682738fe`) | p99_us | 0.381 | 0.381 | 1.0000 |
| Immediately previous (`682738fe`) | max_us | 38.554 | 21.863 | 0.5671 |

## Interpretation and limits

The independent runs do not show a consistent improvement: the immediate-previous comparison is essentially flat in the push run and slightly slower in total time in the PR run, while the frozen-base comparison also varies. Treat these as shared-runner regression checks only; **no performance improvement is claimed**. Maximum samples are especially noisy. Rust/Cargo versions and `uname` are recorded in artifacts; exact CPU model, runner image and load were not available in the sandbox because artifact downloads redirect to a blocked host.

These are not reference-hardware performance results and do not satisfy native IME phase gates.
