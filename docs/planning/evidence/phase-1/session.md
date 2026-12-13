# Evidence — the session layer (T-109)

**Date:** 2026-12-13 · **Branch:** `arena/c685f0bc-drakey` · **Build:** CI (`ubuntu-latest`,
`windows-latest`, `macos-latest`), `cargo test --workspace --all-targets`

## What this covers

That the engine is wrapped by the object an adapter actually drives: one session per focused field,
which knows what the host can do, refuses to compose in a secure field, chooses between editing the
document and composing in a preedit window, and refuses to delete text that the host rewrote.

| Claim | Where it is checked |
|---|---|
| A key is consumed and produces the smallest edit | `crates/drakey-session/src/lib.rs` |
| A secure field composes nothing | unit test + `crates/drakey-session/tests/session.rs` |
| A host that cannot delete before the caret composes in a preedit | unit test + integration test |
| A host that cannot show a preedit does not compose at all | unit test |
| The preedit is committed when the token ends, and only then | integration test |
| A backspace shortens the open word, one raw key at a time | integration test |
| The text around the caret must still match before anything is deleted | unit test + integration test |
| An application on the preedit list composes in a preedit | unit test |
| The session is reachable from C | `crates/drakey-ffi/src/lib.rs` (session ABI tests) |

## The safety rule

The session never deletes text it did not write. Before an edit that would remove characters, it
compares the text the host reported around the caret with the text the engine last produced. If they
do not match, the token is dropped, the key is passed through and the outcome carries
`Status::SurroundingMismatch`. This is the rule that prevents the "the IME deleted my paragraph"
class of bugs ([07 §11](../07-spec-engine.md)).

## Reproduction

```bash
cargo test --workspace --all-targets
```

## What is not covered

- No platform adapter exists, so the session has never run inside a real text field. The host
  simulation in `crates/drakey-session/tests/session.rs` is a model, not a measurement.
- The application list (`data/apps/preedit.toml`) is empty: no application has been *observed* to
  break inline editing, and a guess would be worse than an empty list. The mechanism is implemented
  and tested.
- The session does not choose a method per application yet; that needs the configuration crate.
