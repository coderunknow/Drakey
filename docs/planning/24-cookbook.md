# 24 — Cookbook: concrete recipes for the next implementer

**Status:** Living · **Date:** 2026-12-13
Every recipe here is executable today against the code in `crates/`. If a step stops working, the recipe
is wrong: fix it in the same PR that broke it.

---

## 1. Add a transcript row (the default way to prove behaviour)

```bash
# TSV: keys <TAB> expected word
printf 'vieejt\tviệt\n' >> crates/drakey-core/tests/data/telex.tsv
cargo run -p drakey-cli -- check crates/drakey-core/tests/data/telex.tsv
```

Rules: no spaces in `keys` (a space ends the word); one feature per group; if you are guessing the
expected output, do not add the row — open an issue labelled `needs-oracle`.

For per-key state (progressive text, effects), add a JSONL line:

```json
{"seq":4,"key":{"ch":"e"},"expect":{"consumed":true,"text":"viê"}}
```

```bash
cargo run -p drakey-cli -- replay crates/drakey-core/tests/data/telex.jsonl
```

---

## 2. Add or change a method rule

Current location: `crates/drakey-core/src/spec.rs` — a method is an ordered `Rule` list (`TELEX`,
`SIMPLE_TELEX`, `VNI`, `VIQR`). Primitives live in `method.rs`.

1. Add a `Rule` to the method's `rules` list, in the right order (first applicable wins).
2. Reuse the primitives: `set_tone`, `shape_last`, `horn_pair`, `stroke_d`, `double_vowel`, `remove_all`.
3. Add at least three transcript rows: one success, one "not applicable → literal", one repeat/toggle.
4. Update the conformance table in [08 §4](08-spec-methods.md).

Rules that must hold: `apply` never mutates on `Outcome::Literal`; a modifier with no target is literal;
repeating a tone or shape removes it (provisional policy, see §3).

---

## 3. Change a provisional policy

Provisional behaviours are listed in [22 §3](22-implementation-status.md). To change one:

1. Change the single function (`set_tone`, `telex_w`, `Engine::backspace`, `Engine::escape`).
2. Update the rows in `tests/data/*.tsv` that encode the old behaviour — the transcript diff is the
   review artefact.
3. Update [22 §3](22-implementation-status.md) and, if the decision is irreversible, add an ADR.

Never change a transcript row silently: the diff is the only record of the behavioural change.

---

## 4. Add a CLI subcommand

1. Add the arm in `main()` and a `fn cmd_<name>(args: &[String]) -> ExitCode`.
2. Parse options with `parse_options`; unknown flags are treated as positional, so consume your own
   flags first (see `cmd_bench` for `--max-p99-us`).
3. Return `ExitCode::FAILURE` with an `eprintln!` for user errors — never `panic!`/`unwrap`.
4. Add a unit test for pure helpers and a CI invocation in `.github/workflows/ci.yml` (`run_check ...`).
5. Document it in `USAGE` and in [22 §4](22-implementation-status.md).

---

## 5. Add an OS adapter (the big one)

Prerequisites: read [05 §7](05-architecture.md) and [03](03-platforms.md); decide the capability matrix
row first.

1. Create `adapters/drakey-<platform>-<framework>/`; depend on `drakey-core` directly or via
   `drakey-ffi` if the caller is C/C++/Swift.
2. Keep zero business logic in the adapter: map keys → `Engine::key`, apply `Action` to the host text.
3. Honour the host's signals: disable in secure fields, honour "keyboard disabled" compartments, reset
   on focus change.
4. For every call into Rust: `catch_unwind` at the boundary, null-tolerant, no panics.
5. Add evidence under `docs/planning/evidence/<phase>/`: OS build, app + version, keys typed, result,
   video/screenshot reference.
6. Only then claim support. CI cannot prove IME behaviour; a human recording can.

---

## 6. When CI fails and you cannot read the logs

For same-repository pull requests, the workflow uploads bounded failure details and writes a PR summary comment (`report failed checks`). The comment includes the test-matrix report and cross-target compiler errors when those jobs fail. Read it with:

```bash
gh api "repos/OWNER/REPO/issues/PR/comments?per_page=100" \
  -q '[.[] | select(.user.login=="github-actions[bot]")] | .[-1].body'
```

For fork pull requests, the comment job is intentionally skipped because the workflow does not grant write access to fork code; download the `ci-report-<os>` or `ci-report-targets` artifact from the failed Actions run instead. The bounded report is a convenience for clients that cannot download full runner logs. Failures outside the test and cross-target checks may have only a job result and run link.

---

## 7. Run the performance gate

```bash
cargo run -p drakey-cli -- bench --iters 20000 --max-p99-us 5000
```

Exit code is non-zero when the p99 exceeds the budget, so the same command works locally and in CI. The
budget is a regression tripwire, not a claim: publishable numbers need reference hardware and the
procedure in [15 §6](15-test-benchmark.md).

---

## 8. Checklist before opening a PR

- [ ] `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace` and `drakey check`/`replay` on the touched files
- [ ] Behaviour change? transcripts updated + docs updated + evidence if native
- [ ] New dependency? justified in [06](06-rust-stack-and-licenses.md) and licence-checked
- [ ] No text in logs, no network calls, no `unsafe` outside FFI
- [ ] [22](22-implementation-status.md) updated if the status changed
