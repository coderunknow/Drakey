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

## Current-head check — `95d0159`

The current head additionally contains the deterministic wrong-expectation CLI negative test and rejects invalid C ABI method/tone-style selectors. Its A/B runs used candidate `95d0159edd5844bec3af98a9a014b76f28bb2f6e`, frozen `20676f9c`, and immediate previous `112151bafaf46f2c9294698f2980943927a35f63` (which had the same CLI benchmark implementation).

| Event / comparison | Metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Push / frozen | total_ms | 293.008 | 230.111 | 0.7853 |
| Push / frozen | p50_us | 0.194 | 0.146 | 0.7526 |
| Push / frozen | p90_us | 0.420 | 0.303 | 0.7214 |
| Push / frozen | p99_us | 0.560 | 0.399 | 0.7125 |
| Push / frozen | max_us | 28.095 | 30.961 | 1.1020 |
| Push / previous | total_ms | 229.627 | 229.651 | 1.0001 |
| Push / previous | p50_us | 0.146 | 0.146 | 1.0000 |
| Push / previous | p90_us | 0.302 | 0.303 | 1.0033 |
| Push / previous | p99_us | 0.398 | 0.396 | 0.9950 |
| Push / previous | max_us | 28.261 | 27.907 | 0.9875 |
| PR / frozen | total_ms | 276.092 | 218.633 | 0.7919 |
| PR / frozen | p50_us | 0.177 | 0.134 | 0.7571 |
| PR / frozen | p90_us | 0.386 | 0.282 | 0.7306 |
| PR / frozen | p99_us | 0.514 | 0.366 | 0.7121 |
| PR / frozen | max_us | 34.438 | 35.431 | 1.0288 |
| PR / previous | total_ms | 177.273 | 180.517 | 1.0183 |
| PR / previous | p50_us | 0.110 | 0.110 | 1.0000 |
| PR / previous | p90_us | 0.210 | 0.211 | 1.0048 |
| PR / previous | p99_us | 0.260 | 0.270 | 1.0385 |
| PR / previous | max_us | 42.584 | 44.848 | 1.0532 |

The PR-event run has higher total and p99 versus its immediate prior, while the independent push run is effectively unchanged. Since the compared CLI implementation is the same, this divergence is a noisy runner signal, not a demonstrated regression or improvement; it is retained rather than cherry-picked. Both show the source-level gains relative to the frozen baseline. Artifacts: [push run `49119931188`](https://github.com/coderunknow/Drakey/actions/runs/49119931188), [PR run `49119936278`](https://github.com/coderunknow/Drakey/actions/runs/49119936278).

## Latest complete-CI head check — `28074cc`

The candidate adds the Linux C-ABI smoke test but does not alter the CLI benchmark code. Five paired release Telex trials per baseline were run in push `49120267624` and PR `49120275725`; candidate `28074cc5de852071a35db981967e0c0cf13c8748`, frozen `20676f9c`, immediately previous `95d0159edd5844bec3af98a9a014b76f28bb2f6e`.

| Event / comparison | Metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Push / frozen | total_ms | 230.478 | 213.520 | 0.9264 |
| Push / frozen | p50_us | 0.150 | 0.110 | 0.7333 |
| Push / frozen | p90_us | 0.300 | 0.211 | 0.7033 |
| Push / frozen | p99_us | 0.391 | 0.261 | 0.6675 |
| Push / frozen | max_us | 72.038 | 323.314 | 4.4881 |
| Push / previous | total_ms | 178.579 | 178.410 | 0.9991 |
| Push / previous | p50_us | 0.110 | 0.110 | 1.0000 |
| Push / previous | p90_us | 0.220 | 0.211 | 0.9591 |
| Push / previous | p99_us | 0.260 | 0.260 | 1.0000 |
| Push / previous | max_us | 41.783 | 46.039 | 1.1019 |
| PR / frozen | total_ms | 386.125 | 302.705 | 0.7840 |
| PR / frozen | p50_us | 0.261 | 0.191 | 0.7318 |
| PR / frozen | p90_us | 0.521 | 0.381 | 0.7313 |
| PR / frozen | p99_us | 0.702 | 0.481 | 0.6852 |
| PR / frozen | max_us | 38.443 | 48.440 | 1.2600 |
| PR / previous | total_ms | 308.552 | 301.598 | 0.9775 |
| PR / previous | p50_us | 0.191 | 0.191 | 1.0000 |
| PR / previous | p90_us | 0.381 | 0.381 | 1.0000 |
| PR / previous | p99_us | 0.481 | 0.471 | 0.9792 |
| PR / previous | max_us | 38.392 | 44.312 | 1.1542 |

Against the immediately preceding implementation, the independent push is essentially neutral and PR is modestly faster overall, with unchanged p50/p90; max values are inconsistent and noisy. This is inconclusive, no new gain claim. Against frozen, whole-run and p50/p90/p99 remain lower across both events, with max regressions—again shared-runner evidence only. Artifacts: [push run `49120267624`](https://github.com/coderunknow/Drakey/actions/runs/49120267624), [PR run `49120275725`](https://github.com/coderunknow/Drakey/actions/runs/49120275725).

## Latest head — runtime FFI enable control and invalid scalar test (`ed387d0`)

This candidate changes only FFI behavior/tests and documentation; it does not change the CLI benchmark implementation. Candidate `ed387d0b59e8ef09e0c241f9e2fa70ca683444ed` compared with frozen `20676f9c` and immediately preceding `77b0f8823362fe238f0f5955fe7d019e137dedaf`.

| Event / comparison | Metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Push / frozen | total_ms | 295.129 | 227.556 | 0.7710 |
| Push / frozen | p50_us | 0.190 | 0.140 | 0.7368 |
| Push / frozen | p90_us | 0.411 | 0.290 | 0.7056 |
| Push / frozen | p99_us | 0.531 | 0.360 | 0.6780 |
| Push / frozen | max_us | 37.016 | 37.015 | 1.0000 |
| Push / previous | total_ms | 226.288 | 226.236 | 0.9998 |
| Push / previous | p50_us | 0.140 | 0.140 | 1.0000 |
| Push / previous | p90_us | 0.290 | 0.290 | 1.0000 |
| Push / previous | p99_us | 0.351 | 0.351 | 1.0000 |
| Push / previous | max_us | 37.716 | 35.175 | 0.9326 |
| PR / frozen | total_ms | 350.721 | 276.421 | 0.7882 |
| PR / frozen | p50_us | 0.233 | 0.175 | 0.7511 |
| PR / frozen | p90_us | 0.503 | 0.366 | 0.7276 |
| PR / frozen | p99_us | 0.669 | 0.477 | 0.7130 |
| PR / frozen | max_us | 36.139 | 40.247 | 1.1137 |
| PR / previous | total_ms | 276.533 | 275.715 | 0.9970 |
| PR / previous | p50_us | 0.175 | 0.175 | 1.0000 |
| PR / previous | p90_us | 0.365 | 0.364 | 0.9973 |
| PR / previous | p99_us | 0.478 | 0.477 | 0.9979 |
| PR / previous | max_us | 40.321 | 40.905 | 1.0145 |

Both immediate comparisons are effectively neutral; frozen comparisons retain lower total and percentile values, while maximums do not consistently improve. No new gain is attributed to this FFI-only change. Artifacts: [push run `49121035738`](https://github.com/coderunknow/Drakey/actions/runs/49121035738), [PR run `49121039840`](https://github.com/coderunknow/Drakey/actions/runs/49121039840).

## Pre-optimization freeze — avoid `apply_case` temporary vector

Before the subsequent `apply_case` allocation-removal change, freeze candidate/source `b88f3c12f29720a29ae20e031fcace082dceef5a` (current engine and CLI behavior; this commit itself is docs-only relative to `ed387d0`). The comparison config is unchanged: Ubuntu hosted runner, stable Rust, release CLI, Telex, 20,000 iterations, five paired alternating-order trials per frozen/immediate baseline, checksum guard. The paired candidate medians are kept in separate tables so no candidate result from an immediate-baseline pair is labeled as frozen-baseline evidence.

| Event / comparison | Metric | Baseline | Candidate `b88f3c1` | Candidate / baseline |
|---|---|---:|---:|---:|
| Push `49121237397` / frozen `20676f9c` | total_ms | 388.856 | 302.284 | 0.7774 |
| Push / frozen | p50_us | 0.261 | 0.191 | 0.7318 |
| Push / frozen | p90_us | 0.531 | 0.381 | 0.7175 |
| Push / frozen | p99_us | 0.701 | 0.471 | 0.6719 |
| Push / frozen | max_us | 38.021 | 38.392 | 1.0098 |
| PR `49121242255` / frozen `20676f9c` | total_ms | 383.552 | 301.228 | 0.7854 |
| PR / frozen | p50_us | 0.260 | 0.191 | 0.7346 |
| PR / frozen | p90_us | 0.521 | 0.381 | 0.7313 |
| PR / frozen | p99_us | 0.691 | 0.471 | 0.6816 |
| PR / frozen | max_us | 42.089 | 35.187 | 0.8360 |

For completeness, the distinct immediate-baseline pairs used `ed387d0` and produced these candidate observations; they are not mixed into the frozen table above:

| Event / comparison | Baseline total_ms | Candidate total_ms | Baseline p50/p90/p99_us | Candidate p50/p90/p99_us | Baseline / candidate max_us |
|---|---:|---:|---|---|---|
| Push `49121237397` / previous | 303.000 | 301.749 | 0.191/0.381/0.471 | 0.191/0.381/0.471 | 39.976/50.855 |
| PR `49121242255` / previous | 303.075 | 300.088 | 0.191/0.381/0.480 | 0.191/0.381/0.471 | 44.524/44.524 |

These paired observations form the explicit pre-change checkpoint. The frozen-baseline results and immediate-baseline results remain separately identified and are retained as observed. Raw artifacts are attached to the cited workflow runs.

## Allocation-free case classification candidate — `ee7191b`

The candidate removes the temporary `Vec<char>` built by `apply_case` for every key; case decisions now scan the literal-key iterator once. It adds a mixed-case regression (`vIeEjT` remains `việt`). Frozen comparison: `20676f9c334090794876e6dd30a4caa4b7bbdaf4`; immediately previous green source: `e0e269bfb840a4471484c099e23ede353fb8d5d6` (documentation-only after the frozen pre-change implementation `b88f3c1`). Exact config and paired trial protocol unchanged.

| Event / comparison | Metric | Baseline | Candidate | Candidate / baseline |
|---|---|---:|---:|---:|
| Push `49122017371` / frozen | total_ms | 293.948 | 212.427 | 0.7227 |
| Push / frozen | p50_us | 0.190 | 0.130 | 0.6842 |
| Push / frozen | p90_us | 0.411 | 0.231 | 0.5620 |
| Push / frozen | p99_us | 0.521 | 0.321 | 0.6161 |
| Push / frozen | max_us | 38.507 | 36.224 | 0.9407 |
| Push / previous | total_ms | 226.074 | 212.066 | 0.9380 |
| Push / previous | p50_us | 0.140 | 0.130 | 0.9286 |
| Push / previous | p90_us | 0.290 | 0.231 | 0.7966 |
| Push / previous | p99_us | 0.360 | 0.321 | 0.8917 |
| Push / previous | max_us | 31.918 | 31.767 | 0.9953 |
| PR `49122022302` / frozen | total_ms | 311.195 | 215.900 | 0.6938 |
| PR / frozen | p50_us | 0.208 | 0.134 | 0.6442 |
| PR / frozen | p90_us | 0.439 | 0.258 | 0.5877 |
| PR / frozen | p99_us | 0.616 | 0.348 | 0.5649 |
| PR / frozen | max_us | 39.846 | 43.092 | 1.0815 |
| PR / previous | total_ms | 243.012 | 213.528 | 0.8787 |
| PR / previous | p50_us | 0.155 | 0.133 | 0.8581 |
| PR / previous | p90_us | 0.320 | 0.253 | 0.7906 |
| PR / previous | p99_us | 0.426 | 0.342 | 0.8028 |
| PR / previous | max_us | 57.625 | 35.497 | 0.6160 |

Both independently triggered events trend lower on total and all percentile latency against the immediately previous green SHA; max latency is highly variable and does not support a strong claim. The runner baselines themselves differed substantially between push and PR, so treat this as promising hosted CLI evidence for the no-allocation change, not a hardware claim; an additional identical rerun was blocked because workflow-dispatch permissions were denied and the successful run could not be rerun (`gh run rerun` reported the workflow may be broken). No results were omitted. Artifacts: [push `49122017371`](https://github.com/coderunknow/Drakey/actions/runs/49122017371), [PR `49122022302`](https://github.com/coderunknow/Drakey/actions/runs/49122022302).

### Documentation-only head verification — `daab60d`

The later evidence-only commit changed no source; workflow comparison to `ee7191bf18e5bdd9072c9abb9c2f6c3aec86397c` therefore acts as a same-source control, not a new optimization result. Push `49122217715`: immediately-previous `ee7191b` → docs candidate total 192.162→193.633 ms, p50 0.120→0.120 µs, p90 0.223→0.224 µs, p99 0.301→0.298 µs, max 45.683→46.315 µs. PR `49122222149`: previous total 276.953→277.143 ms, p50 0.170→0.170 µs, p90 0.321→0.321 µs, p99 0.441→0.441 µs, max 46.237→44.274 µs. These control readings are effectively neutral and consistent with no source change; they do not supersede the paired `ee7191b` results above. Against frozen `20676f9c`, push is 280.480→192.688 ms (ratios 0.687 total, 0.656 p50, 0.558 p90, 0.558 p99, 0.926 max); PR is 393.209→277.224 ms (ratios 0.705 total, 0.655 p50, 0.583 p90, 0.603 p99, 1.464 max). The markedly different trials and noisy max reinforce the caution. Artifacts: [push `49122217715`](https://github.com/coderunknow/Drakey/actions/runs/49122217715), [PR `49122222149`](https://github.com/coderunknow/Drakey/actions/runs/49122222149).

A second documentation-only evidence synchronization, `2be6262`, was measured against `daab60d` (also docs-only, with identical source): push `49122451176` baseline→candidate 215.210→212.236 ms, p50/p90/p99 0.130/0.240/0.320→0.130/0.240/0.320 µs, max 37.116→38.608 µs; PR `49122457000` 171.526→170.424 ms, p50/p90/p99 0.101/0.180/0.241→0.101/0.180/0.241 µs, max 26.079→27.392 µs. These same-source controls are effectively neutral (small total-time variation, unchanged percentiles); do not interpret as another optimization win. Their frozen-baseline comparisons and exact ratios appear in workflow annotations; they likewise corroborate the candidate but not independently establish causality. Artifacts: [push `49122451176`](https://github.com/coderunknow/Drakey/actions/runs/49122451176), [PR `49122457000`](https://github.com/coderunknow/Drakey/actions/runs/49122457000).

### Final evidence-head control — `2922d34`

This CI/evidence-only head was compared against its immediate predecessor `c236245`; implementation source is unchanged. Push `49123344168`: previous→candidate total 166.540→170.184 ms, p50/p90/p99 0.100/0.171/0.231→0.101/0.171/0.231 µs, max 27.912→98.630 µs. PR `49123350098`: total 276.738→274.706 ms, p50/p90/p99 unchanged at 0.170/0.320/0.431 µs, max 34.535→35.757 µs. One high push maximum is an outlier; p50/p90/p99 are effectively unchanged in both; small total-time variations point in opposite directions. This is a no-source-change control, not an optimization result. Against frozen baseline, the two events show 225.615→168.267 ms and 385.724→275.413 ms respectively, with p50/p90/p99 lower and max unstable; cross-event totals vary widely, so avoid causal or hardware claims. Annotations and artifacts: [push `49123344168`](https://github.com/coderunknow/Drakey/actions/runs/49123344168), [PR `49123350098`](https://github.com/coderunknow/Drakey/actions/runs/49123350098).
