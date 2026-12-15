# Benchmark baseline and paired A/B results (phase 2)

Status: **open owner decision** on which baseline is frozen in `bench/baseline.sha`. This file records
the facts, the two paired comparisons, and the negative signals. It claims no gain against the frozen PR
baseline.

## 1. The baseline conflict

- The task asks for an immutable baseline at the exact pre-change commit, `20676f9` (the commit this branch
  was cut from, `main`).
- The repository freezes `62d25d7` in `bench/baseline.sha` (commit `ffdd5e9`, introduced by `df30231`).
  `62d25d7` is a PR commit, an ancestor of HEAD, not `main`.
- `20676f9` has no `bench/baseline.sha`. It does provide `drakey bench --json` with `--iters` and
  `--max-p99-us`, and its `cmd_bench` is identical to HEAD's (`diff` of the function is empty), so the
  workload is the same. The JSON fields the harness reads (`total_ms`, `p50_us`, `p99_us`, `checksum`) are
  the same.

**Decision taken here:** `bench/baseline.sha` is **not** changed. The pre-change commit is frozen in a new
file, `bench/pre-change.sha` (`20676f9c334090794876e6dd30a4caa4b7bbdaf4`), and measured by a second, separate
job (`paired-pre-change` in `.github/workflows/bench.yml`). Which baseline the project keeps is an owner
decision (open decision D-bench).

## 2. Method and environment

- Runner: GitHub-hosted `ubuntu-latest`, one job per comparison. Each job builds both trees in release
  mode (`cargo build --release --bin drakey`) with the workflow's `RUSTFLAGS=-D warnings` and
  `CARGO_TERM_COLOR=never`. The toolchain is the runner's default; the workflow does not pin it.
- Paired and interleaved: each repetition runs the baseline and the candidate binaries back to back
  on the same machine. `ITERS=20000`, `REPS=5`.
- Workload: `drakey bench --iters 20000 --json` (the same function in both trees). The `checksum` is a
  behaviour canary and is identical on both sides in every run below.
- Primary figure: the **median** of the five repetitions. Variance: the sample standard deviation of the
  five totals. Supplementary: the best (minimum). Raw runs are published as annotations (one per
  repetition) because the job logs and the artifacts are not reachable from every environment.
- **Absolute times are not comparable across jobs**: each job runs on its own machine. Only the ratio within
  one job is a valid comparison.
- No local timing was possible: there is no Rust toolchain in the sandbox, so every number here comes from CI.

## 3. Results

Each row is one job, with the median ratio of its own pair (candidate over baseline, same machine).

| Run (head) | Baseline | p50 median | p99 median | total median | total stdev | best total |
|---|---|---|---|---|---|---|
| `e3feaee` (before F-13, F-28), run `49478893719` | `62d25d7` | 0.111 → 0.131 µs (+18.0 %) | 0.210 → 0.211 µs (+0.5 %) | 186.771 → 203.303 ms (+8.9 %) | 0.968 → 0.759 | 186.006 → 202.700 ms |
| `afc279d` (F-13), run `49484323905` | `62d25d7` | 0.086 → 0.094 µs (+9.3 %) | 0.154 → 0.153 µs (−0.6 %) | 134.800 → 144.964 ms (+7.5 %) | 2.028 → 1.636 | 134.003 → 144.842 ms |
| `d6dfbd6` (F-13 + F-28), run `49485316871` | `62d25d7` | 0.120 → 0.120 µs (0.0 %) | 0.211 → 0.201 µs (−4.7 %) | 188.154 → 199.226 ms (+5.9 %) | 1.780 → 0.813 | 186.908 → 197.852 ms |
| `d6dfbd6` (F-13 + F-28), run `49485316871` | `20676f9` (pre-change) | 0.141 → 0.071 µs (−49.6 %) | 0.380 → 0.120 µs (−68.4 %) | 218.570 → 119.504 ms (−45.3 %) | 5.164 → 1.865 | 211.733 → 118.596 ms |

Checksums: `1560000` on both sides of every row.

Commits: `e3feaee` (bench run `49478893719`), `afc279d` (`49484323905`), `d6dfbd6` (`49485316871`).
The `20676f9` row is from the same run as the `62d25d7` row for `d6dfbd6`, on a different machine.

## 4. Reading the results

- **Against the pre-change commit (`20676f9`)** the candidate is faster in this paired run by about 45 % in total and
  about 50 % at the median p50. This is one run, on one machine. It shows the branch as a whole against
  `main`, not F-13 or F-28 alone. Repeating the run would give the run-to-run spread, which was not measured.
- **Against the frozen PR baseline (`62d25d7`)** the candidate is slower in the total by 6 to 9 % in each of
  three runs (`e3feaee`, `afc279d`, `d6dfbd6`). The p99 is flat, within 5 %. The p50 ranges from +0 to +18 %
  across the runs, and the medians are quantised to about 1 ns.
- **Attribution**: the gap is already present at `e3feaee`, before F-13 and F-28 (+8.9 % total). The feature
  work does not show a separate regression beyond that: `d6dfbd6` is within the same range. The cause of the
  6 to 9 % gap is therefore **not isolated** to F-13 or F-28. It comes from the changes that the PR made since
  `62d25d7`, and was not investigated further in this round.
- The changes in F-13 and F-28 on the per-key path are small: one key copy (`exact_typed_keys`) for each
  non-letter key in the inline session path, and a macro table check only where a word ends. The session is not
  on the `drakey bench` path (the bench drives the engine), so the bench does not measure the session copy.

## 5. Negative signals (recorded, not hidden)

1. Slower than the frozen PR baseline `62d25d7` by 6 to 9 % in the total, in every run measured.
2. p50 went from +0 % to +18 % against `62d25d7`, depending on the run.
3. The gap was not isolated to F-13 or F-28.
4. Only one run exists for the pre-change comparison; no repeated runs were made to estimate spread.
5. Cross-job absolute times are not comparable: the frozen and the pre-change jobs ran on different machines.

## 6. Open items

- D-bench (owner): which baseline is frozen in `bench/baseline.sha`, `62d25d7` or `20676f9`. Nothing was
  changed silently.
- Investigate the 6 to 9 % total gap against `62d25d7` by bisecting the PR's commits in the engine path,
  with repeated paired runs.
- Measure the session path (`key_inline`) separately, because the bench does not drive the session.
