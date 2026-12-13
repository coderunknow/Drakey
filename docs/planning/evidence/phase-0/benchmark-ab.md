# Evidence: Phase 0 — reproducible CLI benchmark A/B

**Date:** 2026-12-13 UTC · **PR:** [#2](https://github.com/coderunknow/Drakey/pull/2) · **Candidate:** `682738fee28d77d7945702a48662d21a34d918f6`

## Frozen baseline and reproducible configuration

- **Frozen pre-change commit:** `20676f9c334090794876e6dd30a4caa4b7bbdaf4` (green main CI run `49114017674`). It was fixed before implementation; the earlier baseline benchmark did not yield retrievable metrics, so these paired runs establish the baseline measurements retrospectively.
- **Immediately preceding valid commit:** `39b49b47d240bc611d4246e32a8596700bb00990` (successful push and PR CI runs `49117688771` and `49117694011`).
- Candidate `682738fee28d77d7945702a48662d21a34d918f6`; both baseline comparisons ran in each workflow run on the same `ubuntu-latest` runner, with the same stable Rust toolchain and release settings.
- Command per sample: `drakey bench --method telex --iters 20000 --json`; five paired trials per baseline comparison. The built-in corpus is `vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf`.
- Pair order alternates baseline→candidate / candidate→baseline by trial. Reported values are medians of five JSON summaries. `total_ms` is whole benchmark wall time; p50/p90/p99/max are per-key timings. Lower is better for all metrics. The CI job verifies each baseline/candidate checksum pair matches.
- Raw JSON and toolchain metadata are retained as GitHub artifacts for 90 days: [push-run artifact, run `49117943104`](https://github.com/coderunknow/Drakey/actions/runs/49117943104) and [PR-run artifact, run `49117947846`](https://github.com/coderunknow/Drakey/actions/runs/49117947846).

## Push-run results — `49117943104`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 224.210 | 224.388 | 1.0008 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.150 | 0.150 | 1.0000 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.291 | 0.291 | 1.0000 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.390 | 0.381 | 0.9769 |
| Frozen pre-change (`20676f9c`) | max_us | 34.371 | 29.835 | 0.8680 |
| Immediately previous (`39b49b47`) | total_ms | 228.949 | 223.436 | 0.9759 |
| Immediately previous (`39b49b47`) | p50_us | 0.150 | 0.141 | 0.9400 |
| Immediately previous (`39b49b47`) | p90_us | 0.300 | 0.290 | 0.9667 |
| Immediately previous (`39b49b47`) | p99_us | 0.401 | 0.381 | 0.9501 |
| Immediately previous (`39b49b47`) | max_us | 34.482 | 32.639 | 0.9466 |

## Independent PR-event results — `49117947846`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 276.465 | 277.341 | 1.0032 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.179 | 0.181 | 1.0112 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.388 | 0.386 | 0.9948 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.515 | 0.510 | 0.9903 |
| Frozen pre-change (`20676f9c`) | max_us | 33.274 | 44.065 | 1.3243 |
| Immediately previous (`39b49b47`) | total_ms | 261.226 | 277.756 | 1.0633 |
| Immediately previous (`39b49b47`) | p50_us | 0.167 | 0.181 | 1.0838 |
| Immediately previous (`39b49b47`) | p90_us | 0.362 | 0.387 | 1.0691 |
| Immediately previous (`39b49b47`) | p99_us | 0.483 | 0.511 | 1.0580 |
| Immediately previous (`39b49b47`) | max_us | 35.518 | 36.355 | 1.0236 |

## Interpretation and limits

The independently scheduled runs disagree on the immediate-previous comparison (one faster, one slower) and vary substantially overall. This is shared-runner noise, not evidence of a source-level optimization; **no performance improvement is claimed**. The maximum sample is particularly noisy. Rust/Cargo versions and `uname` are recorded in artifacts; exact CPU model, runner image and load were not available in the sandbox because artifact downloads redirect to a blocked host.

These are regression checks only. They do not satisfy reference-hardware performance or native IME phase gates.
