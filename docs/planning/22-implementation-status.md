# 22 — Implementation status

**Status:** Living document · **Updated:** 2026-12-13 · **Branch:** `arena/e70ad434-drakey`

This is the honest delta between the plan (docs 00–21) and the code that exists today. It is updated at
every phase exit; if it disagrees with the code, the code wins and this file is a bug.

---

## 1. What exists

| Crate | Purpose | State |
|---|---|---|
| `crates/drakey-core` | Letter/tone model, syllable model, tone placement, methods as rule data (`spec`), one rule interpreter, composition engine, validation | Implemented, tested |
| `crates/drakey-cli` | `drakey type [--json] / check / replay / bench [--json] / validate / methods` + JSON reader | Implemented, exercised by CI |
| `crates/drakey-ffi` | C ABI v1 (`include/drakey.h`), panic-safe, null-tolerant | Implemented, tested |
| `.github/workflows/ci.yml` | fmt, clippy (`-D warnings`), test, doc, CLI checks and an MSRV gate on Ubuntu/Windows/macOS | Implemented |

Dependency count: **zero** external crates. The core is `std`-only and `#![forbid(unsafe_code)]`; the FFI
crate is the only crate allowed `unsafe`, and every block carries a `SAFETY` comment.

### Engine surface

- `Engine::new(Options { method, tone_style, enabled })`
- `key(char) -> Action::{PassThrough, Replace { before, text }}` with **minimal-diff** edits (common
  prefix is kept; a keystroke that only appends a letter deletes nothing)
- `backspace()`, `escape()`, `reset()`, `text()`, `is_composing()`, `raw_keys()`, `set_tone_style()` (re-renders the open word). A buffered VIQR escape is retained in `raw_keys()` and safely handled by backspace/Escape.
- `Word::is_valid_syllable()` (onset/nucleus/coda + `c/k`, `g/gh`, `ng/ngh`, `qu` constraints)
- Methods: Telex, Simple Telex, VNI, VIQR — each a `MethodSpec` rule list (`Method::spec()`), executed by
  `spec::interpret`; `Engine::from_spec(spec, style)` runs a spec directly. Tone styles: old (`hòa`) and
  new (`hoà`).

### Test inventory

| Layer | Count | Notes |
|---|---|---|
| Unit tests | 35 | letter/tone tables, tone placement, methods, engine, casing, VIQR pending escape, disabled-state semantics, incremental/replay equivalence |
| Transcript tests | 4 suites, 108 rows | one file per method in `crates/drakey-core/tests/data/` |
| Property tests | 5 | determinism, bounded growth, backspace unwind, style invariance, English passthrough |
| Spec (data path) tests | 3 | every transcript row replayed through `MethodSpec`; rule coverage; no duplicate rules |
| Fuzz smoke tests | 2 | 20k deterministic random keys per method, interleaved backspace/Escape/style edits; host stays in sync and edits preserve committed prefix; word stays bounded |
| Orthography tests | 4 | 40 real syllables validate, 8 impossible ones rejected, 20 words round-trip |
| FFI tests | 8 + C smoke | ABI version, end-to-end typing, null-pointer safety, selector rejection, invalid-scalar handling, runtime enable/disable; Linux compiles and executes a C consumer against the public header |
| CLI unit tests | 17 | strict JSON grammar/Unicode/range, replay expectation validation, JSON summaries, option and benchmark bounds |
| CLI integration (CI) | 16 invocations | `check` ×4 methods, deliberately wrong expectation rejection, replay, p99-gated bench, type/method/check/bench JSON, invalid-option rejection, literal dash input, invalid-iteration rejection, version |

Behaviour evidence, with the exact inputs and limits, is in
[`evidence/phase-1/engine.md`](evidence/phase-1/engine.md). All of it runs on three operating systems in CI. There is no platform-specific test yet, because there
is no platform adapter yet.

### Phase audit (roadmap 0–6)

| Phase | Audited state | Exit blockers / evidence boundary |
|---|---|---|
| 0 — Foundations | Partial; workspace, CLI, CI and evidence conventions exist | T-006 corpus generator, full architecture matrix, dependency gates when dependencies exist, open decisions and documentation review remain; no phase-exit claim |
| 1 — Core + walking skeletons | Engine implementation only | 108 transcript rows are below 600; no UniKey/bamboo differential evidence, 24-hour fuzz soak, session layer, or native Windows/macOS/Linux skeletons. This PR only fixes engine/CLI correctness and regression evidence. |
| 2 — Windows alpha/beta | Not started | Depends on T-109/T-111 and Windows host/device tests; no TSF integration or installer exists. |
| 3 — Linux productisation | Not started | Depends on Fcitx/IBus skeletons and GNOME/KDE/Wayland/X11 host validation. |
| 4 — macOS productisation | Not started | Depends on the IMK skeleton, Apple hardware, signing/notarisation and secure-field tests. |
| 5 — 1.0 hardening/release | Not started | Requires shippable platform adapters, real-device soak/security/accessibility evidence and release automation. |
| 6 — Post-1.0 | Deferred by plan | Feature work is gated on 1.0 and its specified licence/privacy/performance decisions. |

---

## 2. What does **not** exist (deliberately, per the plan)

| Planned | Status | Blocked by |
|---|---|---|
| Windows TSF adapter (T-110/T-111) | Not started | Needs a Windows machine for COM/TSF work and on-device evidence; cannot be validated in this sandbox |
| macOS IMK shell (T-112) | Not started | Same |
| Fcitx 5 / IBus engines (T-113/T-114) | Not started | Same |
| `drakey-session` (capabilities, secure fields) | Not started | Follows the first adapter |
| Method files as TOML data (T-104) | Partly: methods are `MethodSpec` rule lists in code, run by one interpreter; the TOML reader + schema check is the next increment | No dependency-free TOML parser yet; the engine seam (`Engine::from_spec`) already exists |
| `drakey-config` (profiles, per-app) | Not started | Next increment after the loader |
| Dictionary / learning / suggestions | Not started | Post-1.0 (ADR-0008) |
| Plugins (WASM) | Not started | Post-1.0 (ADR-0010) |
| Installers, signing, updates | Not started | Phase 2+ |

---

## 3. Deviations from the plan (and why)

| Plan said | Reality | Reason |
|---|---|---|
| Edition 2024, resolver 3 | Edition 2021, resolver 2, MSRV 1.75 | Wider toolchain compatibility for contributors and CI images; nothing in the design needs 2024 |
| Methods are TOML data from day one (ADR-0006) | Methods **are** rule lists (`spec::Rule`) interpreted by one engine; the lists are Rust constants today, the TOML reader is the next task | Keeps Phase 1 dependency-free. `Method::spec()` and `Engine::from_spec()` are the seam: the loader only has to build a `MethodSpec`, not change the engine |
| `serde`/`toml`/`unicode-normalization` in v1 | Not needed yet | Zero-copy composition table makes normalization unnecessary for NFC output; revisit when the config/method loaders land |
| C ABI with `DrakeySession`/`DrakeyHost` and JSON effects | Simpler engine-scoped ABI returning engine-owned UTF-8 | No adapter exists yet; the session layer arrives with the first adapter (T-109/T-110). The header is versioned, so this is an additive change |
| Slack/UniKey behavioural oracle before committing semantics | Not yet recorded | Requires a Windows/macOS machine and native input capture; the engine documents provisional repeat/backspace policies instead |

**Provisional semantics — do not ship as "matches UniKey":**

1. Repeating a tone key removes the tone (`ass` → `a`), repeating a shape key removes the shape.
   `z` (Telex) clears *all* diacritics; `0` (VNI, VIQR) clears only the tone.
2. Leading `w` is `ư` in Telex, literal in Simple Telex.
3. `uo` + horn key shapes both letters (`dư-ơ` → `dươ`), which is required for `được`, `người`.
4. Backspace deletes one raw key and re-renders the word (`pop_key` policy).
5. Escape restores the literal keys typed, case included.
6. In VIQR, `\` makes the next key literal (`d\d` → `dd`, `a\s` → `as`); a doubled `\\` ends the word.

Each of these is a one-line policy change once the recorder in [15 §4](15-test-benchmark.md) produces
transcripts.

---

## 4. How to run

```bash
cargo test --workspace            # unit + transcripts + properties + FFI
cargo run -p drakey-cli -- type --method telex vieejt     # → việt
cargo run -p drakey-cli -- check --json crates/drakey-core/tests/data/telex.tsv
cargo run -p drakey-cli -- methods --json
cargo run -p drakey-cli -- bench
cargo run -p drakey-cli -- validate việt                  # → valid
```

CI runs: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace --all-targets`, `cargo doc --workspace --no-deps` (all with `-D warnings`), the
CLI (`check` per method, JSON summaries, strict invalid-option/iteration tests, `replay`, `bench` with a 5 ms p99 gate, `type --json`, `bench --json`, `--version`) and an MSRV check on
Rust 1.75, on `ubuntu-latest`, `windows-latest` and `macos-latest`. PR #2 three-OS CI evidence is recorded in [`evidence/phase-0/pr-2-ci.md`](evidence/phase-0/pr-2-ci.md). Ubuntu A/B CI compares the frozen pre-change SHA `20676f9c334090794876e6dd30a4caa4b7bbdaf4` and the immediately preceding green SHA against the candidate, with five paired release-mode Telex trials per comparison. Two independent runs measured about 21–22% lower whole-run time and 28–32% lower p99 after key-emission replay reuse; this is not a reference-hardware or native IME claim ([benchmark evidence](evidence/phase-0/benchmark-ab.md)).

---

## 5. Known limitations (stated, not hidden)

- **No real-world input test yet.** No OS adapter means no proof that the engine behaves inside a real
  text field; that is Phase 1's remaining risk and it is a hardware-bound task.
- **Orthography is approximately right, not verified against an oracle.** Tone placement, `gi`/`qu`,
  `ươ`, casing and the special `oa/oe/uy` styles are covered by tests written from the published rules,
  but there is no UniKey transcript comparison yet (T-116/T-117).
- **Nucleus inventory is curated, not exhaustive.** Rare clusters can be rejected by
  `is_valid_syllable`; the list is in one place and easy to extend.
- **No reference-hardware benchmark claim.** CI now runs a five-repeat A/B comparison of the CLI hot path against the frozen pre-change commit; these shared-runner numbers are regression evidence only, not reference-device results ([20 §5](20-criteria.md)).
- **No local Rust build in this environment.** A toolchain was absent; installation through Debian apt was attempted but blocked because package hosts are outside the sandbox's allowed network. Rust formatting, tests, clippy, docs and MSRV are therefore verified by GitHub Actions rather than locally.

---

## 6. Next tasks (in order)

1. `T-104a` TOML method loader + schema validation, replacing the compiled-in tables with data files.
2. `T-109` `drakey-session`: capabilities, secure-field suppression, per-app policy.
3. `T-110` Windows TSF walking skeleton (needs hardware; the largest remaining unknown).
4. `T-116` differential harness against `bamboo-core` (dev-dependency) plus the recording tool.
5. `T-006` corpus generator: full syllable inventory from the letter model, not hand lists.
