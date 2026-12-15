# Evidence: Phase 1 — what the engine is proven to do

**Date:** 2026-12-13 · **Branch:** `arena/e386448e-drakey` · CI runs on Ubuntu, Windows and macOS
(see [`../phase-0/ci-green.md`](../phase-0/ci-green.md) for the workflow and its limits).

This file records what the tests actually demonstrate. It deliberately contains no latency numbers: none
have been measured on reference hardware, so none are claimed.

## 1. Coverage map

| Behaviour | Where it is proven | Example input → output |
|---|---|---|
| Telex tones, shapes, `đ`, literals | `tests/data/telex.tsv` (553 rows), `method::tests` | `vieejt` → `việt`, `dduwowngf` → `đường` |
| Telex `w` fallbacks (`ươ`, `ă`, `ơ`, `ư`, literal) | telex rows + `spec_equivalence` | `thuowng` → `thương`, `aw` → `ă`, `w` → `ư` |
| Simple Telex differences | `tests/data/simple-telex.tsv` (352 rows) | `thuowng` → `thương`; leading `w` stays `w` |
| VNI digits 1–9 | `tests/data/vni.tsv` (384 rows) | `d9u7o7ng2` → `đường` |
| VNI/VIQR `0` removes the tone only | `tests/data/viqr.tsv`, `method::tests::zero_removes_the_tone_only` | `vie^.t0` → `viêt` |
| VIQR punctuation, shapes, escape | `tests/data/viqr.tsv` (396 rows) | `vie^.t` → `việt`, `d\d` → `dd` |
| Methods as data | `tests/spec_equivalence.rs` (3 tests) | every transcript row replayed through `MethodSpec` |
| Casing | `engine::tests::{capitals_are_preserved, modifiers_do_not_change_capitalisation}` | `VIEEJT` → `VIỆT`, `aS` → `á`, `bS` → `bs` |
| Backspace exactness | `engine::tests::backspace_rewinds_the_word_exactly`, property test | pop a key, re-render |
| Escape | `engine::tests::{escape_restores_typed_keys, escape_preserves_the_typed_case}` | `VIEEJT` + Esc → `VIEEJT` |
| Tone style switch | `engine::tests::tone_style_can_change_mid_word` | `hoaf` `hòa` → `hoà` with a 2-char edit |
| Determinism, bounded growth, English passthrough | `tests/properties.rs` (5 tests) | same keys ⇒ same actions |
| Real syllables validate | `tests/orthography.rs` (4 tests) | 40 words valid, 8 impossible spellings rejected |
| Robustness under random typing | `tests/fuzz_smoke.rs` (2 tests) | 20k keys × 4 methods: host text always ends with the pending word, no unbounded growth |
| C ABI | `crates/drakey-ffi/src/lib.rs` (20 tests in the file) | ABI version, end-to-end typing, null safety, header/ABI agreement; the rest cover the session and the policy over the ABI |

## 2. Invariants and how they are enforced

1. **The rendering is a pure function of the raw key history.** `Engine::build` replays every stored key;
   backspace pops one key and replays. A property test asserts the rendered text never depends on how the
   engine arrived there.
2. **Edits are minimal.** `emit` keeps the common prefix and replaces the suffix, so typing a letter never
   deletes the word. Asserted by `drakey type --json` checks and by the tone-style test (a style flip
   replaces two characters, not four).
3. **A method cannot drift from its data.** `method::apply` interprets `MethodSpec`; there is no second
   code path. `spec_equivalence` replays all 108 transcript rows through the data path.
4. **Modifiers never invent case.** Case comes from literal keys only; the escape char and tone keys are
   excluded.
5. **The FFI cannot unwind into a host.** Every entry point catches panics and returns a pass-through
   status; the header and the export list are compared by a test.

## 3. Not proven yet

- Behaviour inside a real application (no TSF/IMK/IBus/Fcitx adapter exists).
- Agreement with UniKey on the provisional policies (repeat cancels, leading `w`, `uo` pairing, backspace
  and escape semantics). These are documented in [`../../22-implementation-status.md`](../../22-implementation-status.md) §3.
- Anything about dictionaries, learning, macros, emoji, clipboard history or plugins: not started.
- Performance against the targets in [`../../15-test-benchmark.md`](../../15-test-benchmark.md): the CI
  benchmark is a 5 ms tripwire on shared runners, not a measurement.
