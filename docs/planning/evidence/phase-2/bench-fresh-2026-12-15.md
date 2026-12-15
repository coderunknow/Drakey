# Fresh frozen-baseline benchmark (2026-12-15)

## Frozen comparison

- **Baseline source commit:** `e414b68f40e7aee3689591dc986e901dc72f7b1b`
- **Candidate source commit:** `c22b85336e2b7184757073401614e208aeb1fc1f`
- **Benchmark run:** GitHub Actions run [49542487574](https://github.com/coderunknow/Drakey/actions/runs/49542487574)
- **Fresh-baseline job:** `paired A/B vs fresh frozen baseline (ubuntu, release)`, job `152535073401`, successful.
- The only candidate changes versus the frozen source are benchmark-workflow instrumentation and the frozen-SHA file; engine and CLI sources are unchanged. This is a calibration run before product changes, not evidence of a product performance improvement.

## Exact workload and build configuration

- GitHub-hosted `ubuntu-latest`; same runner for both builds and all interleaved pairs.
- `cargo build --release --manifest-path <tree>/Cargo.toml --bin drakey` for both trees.
- `RUSTFLAGS=-D warnings`, `CARGO_TERM_COLOR=never`; runner-provided Rust toolchain is not pinned by this workflow.
- Command: `drakey bench --iters 20000 --json`; 5 baseline/candidate pairs, baseline first in each pair.
- The CLI benchmark uses its default Telex options, constructs a fresh engine for each iteration, and processes the fixed built-in corpus in `crates/drakey-cli/src/main.rs::cmd_bench`.
- Behaviour checksum: `1,560,000` on every side and repetition.

## Raw per-repetition evidence

Values are transcribed from the fresh-baseline job's per-repetition GitHub check annotations (`.github#43`–`.github#48`). Times are p50/p99 in microseconds and total in milliseconds.

| Rep | Baseline p50 | Candidate p50 | Baseline p99 | Candidate p99 | Baseline total | Candidate total | Checksum (both) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.080 | 0.080 | 0.170 | 0.150 | 131.610 | 129.063 | 1,560,000 |
| 2 | 0.080 | 0.080 | 0.140 | 0.130 | 128.284 | 127.261 | 1,560,000 |
| 3 | 0.080 | 0.080 | 0.130 | 0.130 | 128.393 | 127.976 | 1,560,000 |
| 4 | 0.080 | 0.080 | 0.201 | 0.131 | 136.010 | 129.799 | 1,560,000 |
| 5 | 0.080 | 0.090 | 0.130 | 0.220 | 126.545 | 149.670 | 1,560,000 |

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.080 | 0.080 | 0.000 | 0.004 | 0.080 | 0.080 |
| p99 (µs) | 0.140 | 0.131 | 0.031 | 0.039 | 0.130 | 0.130 |
| total (ms) | 128.393 | 129.063 | 3.743 | 9.507 | 126.545 | 127.261 |

## Interpretation and limits

- The benchmark checksum is unchanged. The engine's p50 median is unchanged; p99 medians are within the observed spread.
- Total median is 0.670 ms (+0.52%) for the candidate, with larger candidate run-to-run variation and a 149.670 ms outlier. This is a **negative/noisy signal**, not a demonstrated regression or gain; the candidate-only workflow changes do not touch the benchmarked engine.
- The workflow uploaded `paired-fresh.jsonl`, but `gh run download` failed with `EOF` from the Actions artifact blob host. The available per-repetition check annotations provide the raw p50, p99, total and checksum fields above; p90/max and the raw JSONL are unavailable in this environment and are not inferred.
- This run freezes the pre-product-change source/config/workload. Subsequent code candidates will be paired against the same SHA and workload by `paired-fresh-baseline`.

## Follow-up after the parser resource-limit change

- **Candidate:** `b8fe378deed57a558bf939d0a5840a8d7175b143` (bounded TOML parser work, tests and evidence docs).
- **Run:** [49542993951](https://github.com/coderunknow/Drakey/actions/runs/49542993951), fresh-baseline job `152536831727`, successful. Same baseline SHA, runner class, build flags, CLI command and five interleaved repetitions as above.
- This CLI benchmark does not parse TOML, so no speedup from the parser change is expected or claimed. Checksums remain `1,560,000`.

| Rep | Baseline p50 | Candidate p50 | Baseline p99 | Candidate p99 | Baseline total | Candidate total | Checksum (both) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.080 | 0.080 | 0.121 | 0.121 | 122.613 | 124.084 | 1,560,000 |
| 2 | 0.080 | 0.080 | 0.150 | 0.130 | 125.981 | 123.109 | 1,560,000 |
| 3 | 0.080 | 0.080 | 0.121 | 0.121 | 123.293 | 123.125 | 1,560,000 |
| 4 | 0.080 | 0.080 | 0.121 | 0.121 | 123.412 | 124.034 | 1,560,000 |
| 5 | 0.080 | 0.080 | 0.131 | 0.130 | 127.993 | 124.035 | 1,560,000 |

| Metric | Baseline median | Candidate median | Baseline sample stdev | Candidate sample stdev | Baseline best | Candidate best |
|---|---:|---:|---:|---:|---:|---:|
| p50 (µs) | 0.080 | 0.080 | 0.000 | 0.000 | 0.080 | 0.080 |
| p99 (µs) | 0.121 | 0.121 | 0.013 | 0.005 | 0.121 | 0.121 |
| total (ms) | 123.412 | 124.034 | 2.262 | 0.512 | 122.613 | 123.109 |

The total median is +0.622 ms (+0.50%) while the two per-key medians are unchanged. This is a small, noisy negative signal on a workload that does not exercise the changed parser; no performance effect is attributed to the code change. Raw fields above come from check annotations; the JSONL artifact download remains blocked by an `EOF` from the Actions artifact host.
