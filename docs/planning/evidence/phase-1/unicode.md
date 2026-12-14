# Evidence — the Unicode output forms (09 §2)

**Date:** 2026-12-14 · **Branch:** `arena/c685f0bc-drakey` · **Build:** CI (`ubuntu-latest`,
`windows-latest`, `macos-latest`), `cargo test --workspace --all-targets`

## What this covers

Vietnamese has a precomposed character for every letter, shape and tone combination, so the engine
writes NFC by default. The plan also asks for NFD (base letter plus combining marks) for the tools
that expect it, and it asks that the text a host reports around the caret be compared in the same
form as the engine's output ([09 §2](../09-spec-charset.md)).

| Claim | Where it is checked |
|---|---|
| The engine writes NFC by default | `crates/drakey-core/src/engine.rs`, `crates/drakey-core/src/unicode.rs` |
| The engine can write NFD, from the start or mid-word | `Engine::set_unicode_form`, unit test in `engine.rs`, integration test in `crates/drakey-session/tests/session.rs` |
| NFD and NFC round-trip over the Vietnamese repertoire | unit test in `crates/drakey-core/src/unicode.rs` |
| The conversion is idempotent and leaves other text alone | unit test in `crates/drakey-core/src/unicode.rs` |
| The session compares the host's text in the form the engine produces | unit test in `crates/drakey-session/src/lib.rs` |
| The C ABI can switch the form | `crates/drakey-ffi/src/lib.rs` |
| The CLI can ask for NFD | `drakey type --nfd`, checked in CI |

## The conversion

`drakey-core::unicode` converts between the two forms for the Vietnamese repertoire only: the
letters of `drakey-core::letter` and the eight combining marks that build them. Every other
character is passed through unchanged, so a conversion never loses or invents text.

| Text | NFC | NFD |
|---|---|---|
| `việt` | `việt` | `vie` + U+0302 + U+0323 + `t` |
| `Tiếng` | `Tiếng` | `Tie` + U+0302 + U+0301 + `ng` |
| `đ` | `đ` | `d` + U+0335 |
| `Đ` | `Đ` | `Đ` (no canonical decomposition) |
| `ư` | `ư` | `u` + U+031B |

The shape mark comes before the tone mark, which is the canonical order for the Vietnamese marks
(all of them have combining class 230).

## Reproduction

```bash
cargo run -p drakey-cli -- type --nfd vieejt        # vie◌̂◌̣t
cargo run -p drakey-cli -- type --unicode nfd vieejt # the same
cargo test -p drakey-core unicode
cargo test -p drakey-session
```

## What is not covered

- The conversion is **not** a general Unicode normalizer. It covers the Vietnamese repertoire; text
  outside it is passed through unchanged, so a host that reports, say, a Hebrew letter with a mark
  is not normalised. The plan asks for the `unicode-normalization` crate for this
  ([09 §2](../09-spec-charset.md)); the zero-dependency policy of the workspace forbids it for now.
  The conversion is therefore restricted, and a general normalizer is the honest follow-up.
- `Đ` has no canonical decomposition, so it is left alone in NFD. The behaviour matches the Unicode
  standard, but it means the NFD form of `đ` and `Đ` have a different number of characters.
- No platform adapter exists, so the form has never been negotiated with a real host.
