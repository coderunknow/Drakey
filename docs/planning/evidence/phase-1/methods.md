# Evidence — method files (T-104)

**Date:** 2026-12-13 · **Branch:** `arena/c685f0bc-drakey` · **Build:** CI (`ubuntu-latest`,
`windows-latest`, `macos-latest`), `cargo test --workspace --all-targets`

## What this covers

That a method is *data*: the rule list of a method can live in a file, the file is checked before it
is used, and the engine runs it exactly like a method that is compiled in.

| Claim | Where it is checked |
|---|---|
| The four built-in methods have a file that describes them | `crates/drakey-methods/tests/built_in_equivalence.rs` |
| A loaded method types every transcript row like the built-in one | the same file |
| A file with an unknown field, an unknown condition or a tie between two rules is rejected | `crates/drakey-methods/src/lib.rs` (unit tests) |
| The TOML reader handles the subset the schema needs | `crates/drakey-methods/src/toml.rs` (unit tests) |
| The command line can check and use a method file | `.github/workflows/ci.yml` (`cli-method-check`, `cli-method-type`) |

## Reproduction

```bash
cargo test --workspace --all-targets
cargo run -p drakey-cli -- method check data/methods/telex.toml
cargo run -p drakey-cli -- type --method-file data/methods/telex.toml vieejt   # → việt
```

CI runs the same two commands on the three operating systems.

## The files

| File | Method | Rules |
|---|---|---|
| `data/methods/telex.toml` | `telex` | 16 |
| `data/methods/simple-telex.toml` | `simple-telex` | 12 |
| `data/methods/vni.toml` | `vni` | 11 |
| `data/methods/viqr.toml` | `viqr` | 11 |

`crates/drakey-methods/tests/built_in_equivalence.rs` asserts that the rule list of every file is
*equal* to the rule list of the compiled-in method — same rules, same order, same escape character —
and that both type every transcript row of the corpus to the same text.

## What is not covered

- The condition vocabulary of the plan
  ([08 §3.2](../08-spec-methods.md)) is wider than the loader: `tone_absent`, `shape_absent_for`,
  `preceded_by`, `rime_in` and the boolean composition (`all`/`any`/`not`) are **not** implemented. A
  file that uses them is rejected with a message, never half-read.
- The configuration names a method directory with `method_dir`; `drakey methods --config` lists and
  checks its `*.toml` files. The implicit `<config_dir>/methods/` is not read: the directory must be named.
- The loader is strict by design: a file with a field the schema does not define is rejected. A
  future version may want a warning instead.

## Deviations

- The plan says the methods are "TOML data from day one" (ADR-0006). The rule lists exist in both
  forms — Rust constants and TOML files — and a test keeps them equal. The Rust constants are what
  the FFI and the built-in paths use, because they cannot fail to load.
