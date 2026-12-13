# Evidence: Phase 0 — reproducible CLI benchmark A/B

**Date:** 2026-12-13 UTC · **PR:** [#2](https://github.com/coderunknow/Drakey/pull/2) · **Candidate:** `4d4eb6a2d69ffd220cc6bebc6075a87842cc67ef`

## Frozen baseline and reproducible configuration

- **Frozen pre-change commit:** `20676f9c334090794876e6dd30a4caa4b7bbdaf4` (green main CI run `49114017674`). It was fixed before implementation; earlier benchmark attempts did not yield retrievable metrics, so these paired runs establish the frozen baseline measurements retrospectively.
- **Immediately preceding valid commit:** `c9a9a1c671dd9dd9a36b123136c0cd88518a03c5` (successful push and PR CI runs `49118541151` and `49118547736`). It contains the pre-optimization engine source.
- Both comparisons were run for candidate `4d4eb6a2d69ffd220cc6bebc6075a87842cc67ef` in each CI event on the same `ubuntu-latest` runner, using the same stable Rust toolchain and release settings.
- Command per sample: `drakey bench --method telex --iters 20000 --json`; five paired trials per baseline comparison. The built-in corpus is `vieejt nam hoaf khoer thuyr nguowif dduwowngf truwowngf`.
- Pair order alternates baseline→candidate / candidate→baseline by trial. Values are medians of five JSON summaries. `total_ms` is whole benchmark wall time; p50/p90/p99/max are per-key timings. Lower is better. Each baseline/candidate checksum pair matched.
- Raw JSON and metadata are retained as GitHub artifacts for 90 days: [push run `49118933118`](https://github.com/coderunknow/Drakey/actions/runs/49118933118) and [PR run `49118938634`](https://github.com/coderunknow/Drakey/actions/runs/49118938634).

## Push-run results — `49118933118`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 385.994 | 302.793 | 0.7845 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.260 | 0.191 | 0.7346 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.521 | 0.381 | 0.7313 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.701 | 0.480 | 0.6847 |
| Frozen pre-change (`20676f9c`) | max_us | 45.195 | 46.147 | 1.0211 |
| Immediately previous (`c9a9a1c6`) | total_ms | 384.204 | 302.148 | 0.7864 |
| Immediately previous (`c9a9a1c6`) | p50_us | 0.260 | 0.191 | 0.7346 |
| Immediately previous (`c9a9a1c6`) | p90_us | 0.530 | 0.381 | 0.7189 |
| Immediately previous (`c9a9a1c6`) | p99_us | 0.691 | 0.471 | 0.6816 |
| Immediately previous (`c9a9a1c6`) | max_us | 41.217 | 28.570 | 0.6932 |

## Independent PR-event results — `49118938634`

| Comparison | Median metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Frozen pre-change (`20676f9c`) | total_ms | 347.710 | 272.250 | 0.7830 |
| Frozen pre-change (`20676f9c`) | p50_us | 0.230 | 0.172 | 0.7478 |
| Frozen pre-change (`20676f9c`) | p90_us | 0.501 | 0.359 | 0.7166 |
| Frozen pre-change (`20676f9c`) | p99_us | 0.665 | 0.475 | 0.7143 |
| Frozen pre-change (`20676f9c`) | max_us | 53.205 | 46.291 | 0.8700 |
| Immediately previous (`c9a9a1c6`) | total_ms | 349.570 | 272.269 | 0.7789 |
| Immediately previous (`c9a9a1c6`) | p50_us | 0.233 | 0.172 | 0.7382 |
| Immediately previous (`c9a9a1c6`) | p90_us | 0.503 | 0.357 | 0.7097 |
| Immediately previous (`c9a9a1c6`) | p99_us | 0.661 | 0.475 | 0.7186 |
| Immediately previous (`c9a9a1c6`) | max_us | 37.698 | 36.852 | 0.9776 |

## Interpretation and limits

Both independent CI events show similar reductions against the immediately preceding implementation: roughly 21–22% lower whole-run time, 25–29% lower p50/p90, and 28–32% lower p99. This supports the narrow claim that reusing the already replayed `Word` during key emission improves this CLI workload on these runners. Max-sample results vary and do not consistently improve. These shared-runner results are not reference-hardware measurements and do not establish a native-adapter or user-perceived latency gain. Rust/Cargo versions and `uname` are retained in artifacts; exact CPU model, runner image and load were not available in the sandbox because artifact downloads redirect to a blocked host.

## Final-head check — test-only continuation `0126dec`

After the measured optimization, commit `0126dec544972899897c7c1616d970bbeaa9adb8` only extends the fuzz-smoke regression tests and updates test inventory documentation; it does not change engine/CLI implementation. Push run `49119383249` and PR run `49119389252` repeated A/B against frozen `20676f9c` and immediately preceding `d5251258e966f0db2f959a05946328492fc8366e`.

| Event / comparison | Metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Push / frozen | total_ms | 293.450 | 226.274 | 0.7711 |
| Push / frozen | p50_us | 0.190 | 0.140 | 0.7368 |
| Push / frozen | p90_us | 0.410 | 0.290 | 0.7073 |
| Push / frozen | p99_us | 0.530 | 0.360 | 0.6792 |
| Push / frozen | max_us | 38.527 | 36.444 | 0.9459 |
| Push / previous | total_ms | 226.314 | 225.769 | 0.9976 |
| Push / previous | p50_us | 0.140 | 0.140 | 1.0000 |
| Push / previous | p90_us | 0.290 | 0.290 | 1.0000 |
| Push / previous | p99_us | 0.351 | 0.351 | 1.0000 |
| Push / previous | max_us | 39.188 | 31.818 | 0.8119 |
| PR / frozen | total_ms | 276.092 | 218.633 | 0.7919 |
| PR / frozen | p50_us | 0.177 | 0.134 | 0.7571 |
| PR / frozen | p90_us | 0.386 | 0.282 | 0.7306 |
| PR / frozen | p99_us | 0.514 | 0.366 | 0.7121 |
| PR / frozen | max_us | 34.438 | 35.431 | 1.0288 |
| PR / previous | total_ms | 218.525 | 218.897 | 1.0017 |
| PR / previous | p50_us | 0.134 | 0.135 | 1.0075 |
| PR / previous | p90_us | 0.280 | 0.280 | 1.0000 |
| PR / previous | p99_us | 0.366 | 0.365 | 0.9973 |
| PR / previous | max_us | 14.863 | 32.904 | 2.2138 |

The same-code immediate comparisons are effectively neutral for total and percentile timings; maxima are highly noisy. These latest results validate no further performance change from the test-only commit. They do not replace the source-level comparison (`4d4eb6a` vs `c9a9a1c`) above, and no additional performance improvement is claimed. Artifacts: [push run `49119383249`](https://github.com/coderunknow/Drakey/actions/runs/49119383249), [PR run `49119389252`](https://github.com/coderunknow/Drakey/actions/runs/49119389252).
