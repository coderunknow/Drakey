# M24 — no text in any log (automated scan)

**Criterion** ([20 §M24](../../20-criteria.md)): no text in any log, checked by an automated scan.
Phase 2 adds the scan; the criterion was "met by construction" in Phase 1 and needed a test.

## What is checked

| Check | Test | Where |
|---|---|---|
| No printing, logging, process start or network call in the production code of the library crates (`core`, `methods`, `session`, `config`, `ffi`) | `the_library_crates_neither_log_nor_reach_the_network` | `crates/drakey-core/tests/no_text_in_logs.rs` |
| The library crates depend only on crates of the workspace (no outside code that could log) | `the_library_crates_depend_only_on_the_workspace` | same file |

The scan skips comment lines and the `#[cfg(test)]` module of each file. The forbidden list is in the
test: `println!`, `eprintln!`, `print!`, `eprint!`, `dbg!`, `log::`, `tracing::`, the standard
output and error streams, `std::net`, `TcpStream`, `UdpSocket`, `std::process`, `Command::new`.

## What is not covered

- The command-line tool (`drakey-cli`) is not scanned. Printing is its job, and its output is the text
  the user asked for (`drakey type`). Its diagnostics (`drakey diagnose`) are a text-free report by
  design ([14 T-210](../../14-roadmap.md)).
- The scan is textual. It catches a logging call that is written in the usual way; a call built
  through a macro or an indirect path is not seen. It is a regression guard, not a proof.
- The scan stops at the first `#[cfg(test)]` line of each file (`take_while` in `no_text_in_logs.rs`). Production
  code placed after a test module is therefore not scanned. Keep test modules at the end of a file, or extend
  the scan before relying on it for code that follows one.
- The dependency check reads only the `[dependencies]` table of each `Cargo.toml` for `path =` entries. Target-specific
  tables (`[target.*.dependencies]`) are not read, and a path is not checked to stay inside the workspace. It
  is a guard for the workspace's no-third-party-dependency state, not a general supply-chain check.
- Adapters (TSF, IMK, IBus/fcitx5) are not in the library crates yet. M24 must be re-verified per
  adapter when each one lands ([20 §6](../../20-criteria.md): "must be re-verified per adapter").

## Result

Run with `cargo test -p drakey-core --test no_text_in_logs` in CI (the `test` job on the three
runners). The scan finds no hit in the production code of the five library crates.

Recorded on commit `ab2b68a`: CI run 49317398762, test jobs green on ubuntu, windows and macOS.
