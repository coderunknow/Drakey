# 22 — Implementation status

**Status:** Living document · **Updated:** 2026-12-15 · **Branch:** `arena/0976fe44-drakey`

This is the honest delta between the plan (docs 00–21) and the code that exists today. It is updated at
every phase exit; if it disagrees with the code, the code wins and this file is a bug.

---

## 1. What exists

| Crate | Purpose | State |
|---|---|---|
| `crates/drakey-core` | Letter/tone model, syllable model, tone placement, methods as rule data (`spec`), one rule interpreter, composition engine, validation | Implemented, tested |
| `crates/drakey-methods` | Method files: a dependency-free TOML reader (`toml`) and the method schema loader (`load`) | Implemented, tested |
| `crates/drakey-session` | The adapter-facing session: capabilities, secure fields, inline/preedit, the surrounding-text guard | Implemented, tested |
| `crates/drakey-config` | The configuration file (schema 1): engine settings and per-application rules | Implemented, tested |
| `crates/drakey-cli` | `drakey shell` (interactive typing: one line of keys, one line of text) / `drakey type [--json] [--stdin] [--nfd] [--config F] / check / replay` (characters, Backspace and Escape) / bench [--json] / validate [--stdin] [--json] / method check / config check\|show / apps / methods / diagnose [--json]` + strict bounded JSON reader | Implemented; new JSON diagnostics and editing-key transcript checks await CI |
| `apps/settings` (own workspace) | Settings window (egui 0.38, glow backend): method, tone placement, inline editing, output form; a try-it box with a 64 KiB preview-work cap that preserves oversized pasted input; saves only through a check that the file loads, and keeps every other line. Settings reads are capped at 1 MiB. The browser playground is `drakey serve` in `crates/drakey-cli`. | Implemented; the new Ubuntu/Windows/macOS workflow matrix and Ubuntu cargo-deny audit are configured. Native window display is not tested; no native IME is integrated |
| `crates/drakey-ffi` | C ABI v1 (`include/drakey.h`): the engine and the session, panic-safe, null-tolerant | Implemented, tested |
| `data/methods/*.toml` | The four built-in methods in the data form the loader reads | Implemented, checked by CI |
| `data/apps/preedit.toml` | The applications that must compose in a preedit window | Implemented, empty until an application is observed to break inline editing |
| `data/config/drakey.toml` | The configuration file, schema 1 | Implemented, checked by CI |
| `docs/user-guide.md` | English and Vietnamese guide to the current CLI, settings preview, limits, privacy, and pre-alpha limitations | Draft for current preview; not a complete 1.0 user guide |
| `docs/testing/human-test-plan.md` | Reproducible smoke steps for CLI methods, JSON diagnostics, editing replay and settings preview, with safe-evidence rules | Ready for human preview testing only; explicitly not native app-matrix evidence |
| `.github/workflows/ci.yml` | fmt, clippy (`-D warnings`), test, doc, CLI checks and MSRV gate; Ubuntu, Windows x64, Windows ARM64 and macOS matrix; bounded diagnostics for test and cross-target failures; third-party actions pinned to verified commit SHAs | Root CI passed on all four runners and the cross-target check passed at `5325726`; settings format/lint/test/build passed on Ubuntu, Windows and macOS, and its dependency audit passed on Ubuntu. Benchmarks and fuzz soak passed. CodeRabbit was skipped for quota; human/native/release gates remain blocked |

The portable root workspace has **zero** registry dependencies; the core is `std`-only and `#![forbid(unsafe_code)]`. The separate settings workspace depends on `eframe` 0.38 and its transitive GUI stack. Its audit identified `clipboard-win` 5.5.0 and `error-code` 3.4.0 (BSL-1.0) plus `epaint_default_fonts` 0.38.1 (OFL-1.1 and Ubuntu-font-1.0); exact-version exceptions are proposed in ADR-0013 and ADR-0014. CI verifies the proposed policy, but maintainer/license approval and release-notice verification remain outstanding. No settings `Cargo.lock` is committed, so the workflow resolves dependencies at build time; this is not a reproducible release graph. No release artifacts or complete generated third-party notice inventory exist yet. The FFI crate is the only current root crate allowed `unsafe`, and every block carries a `SAFETY` comment.

### Engine surface

- `Engine::new(Options { method, tone_style, enabled, max_token_chars, unicode })`; `unicode` is the
  output form: NFC (precomposed, the default) or NFD (base letter plus combining marks)
- `key(char) -> Action::{PassThrough, Replace { before, text }}` with **minimal-diff** edits (common
  prefix is kept; a keystroke that only appends a letter deletes nothing)
- `backspace()`, `escape()`, `reset()`, `text()`, `shown()` (borrowed), `is_composing()`, `raw_keys()`,
  `set_tone_style()` and `set_unicode_form()` (both re-render the open word)
- `Word::is_valid_syllable()` (onset/nucleus/coda + `c/k`, `g/gh`, `ng/ngh`, `qu` constraints)
- Methods: Telex, Simple Telex, VNI, VIQR — each a `MethodSpec` rule list (`Method::spec()`), executed by
  `spec::interpret`; `Engine::from_spec(spec, style)` runs a spec directly. Tone styles: old (`hòa`) and
  new (`hoà`).
- A `MethodSpec` owns its rules, so a method can be built at run time: `drakey-methods` reads
  `data/methods/*.toml` and `Engine::from_spec` runs the result with no change to the engine. The escape
  character is part of the spec, not a special case for VIQR.
- `drakey_session::Session` is what an adapter drives: `key()`, `backspace()`, `escape()`, `event()` and
  the policy setters. It returns `Outcome { consumed, effects, status }` with the effects
  `Replace`, `Preedit` and `CommitPreedit`.
- The session refuses to compose in a secure field, chooses inline or preedit from the host
  capabilities and the application list, and **checks the text around the caret before it deletes
  anything**: if the host rewrote the text, the token is dropped instead of applied to the wrong
  place. The session keeps its own model of the text at the caret (the host's report, updated with
  every edit it asks for), so the check stays meaningful even when the host reports only once, and
  the host's text is normalised into the form the engine produces before it is compared.
- `drakey_config::Config` reads the configuration file (schema 1): the method, the tone style, the
  inline policy, the Unicode form, the token limit and the per-application rules (name, enabled,
  method override, preedit, reason). An older or unknown schema version and an unknown field are
  errors. A newer schema version is read with the defaults and a warning (`Config::load`, ADR-0012).
- A **profile** is a named set of settings in the configuration file: it changes the method, the
  tone style, the inline policy, the Unicode form or the token limit, and it may carry its own
  per-application rules, which win over the rules of the file. `drakey type --config F --profile P`
  uses them; a profile that does not exist is an error, never a silent default.
- The per-application rules reach the session: `Session::set_app_rules` (and `add_app_rule`,
  `clear_app_rules`) apply the rule of the application in focus whenever the focus changes. A rule
  can switch the Vietnamese engine off, choose the method of that application and ask for a preedit
  window. The method goes back to the one of the session when the focus leaves the application.
  The C ABI exposes the same thing (`drakey_session_add_app_rule`,
  `drakey_session_clear_app_rules`).
- **The deletion count is in code points** — engine, session, C ABI and host all count the same way
  ([07 §10](07-spec-engine.md)). The common prefix of two renderings is found at grapheme-cluster
  granularity, so a replacement never splits a letter: the base and its marks are one unit.

- **Text expansions (F-28)**: `drakey_core::Macros` maps a key of 1 to 16 ASCII letters, case-sensitive,
  to a text of 1 to 256 characters with no control characters. When a word ends with a non-letter key
  and the typed keys are exactly a macro key, the engine returns one `Replace`: the word becomes the
  text and the break key is part of the same edit. Escaped keys never match. A disabled engine expands
  nothing. The table is read from its own file (`drakey_config::parse_macros`, `schema = 1`, one
  `[[macro]]` table per expansion), not from `config.toml`, because the configuration loader refuses
  unknown fields (ADR-0012). `drakey type --macros F` applies it; `drakey macros check F` validates it.
  `Session::set_macros` gives the table to the engine.
- **Restore last word (F-13)**: after a word is ended by a break key in inline mode, the session keeps
  the word's text and its keys for one step. `Session::restore_last_word(around)` replaces the word
  with the keys the user typed, when the host's text before the caret (`around`, read now) still ends
  with the word and its break key. It is refused without that text, in preedit or secure fields, and
  after any other key or event. A word restores once. A word that used the escape key is not kept,
  because the escape character is not in the text. C ABI: `drakey_session_restore_last_word`.
- **Batch syllable validation:** `drakey validate --stdin` reads one word per line, skips empty lines,
  validates all non-empty rows, reports their original line numbers, caps total input at 1 MiB and each
  word at 256 Unicode scalar values, and exits unsuccessfully if any row is invalid. `--json` emits one
  JSON record per non-empty input row.
- **Privacy-safe diagnostics:** `drakey diagnose --config F` validates bounded method files referenced
  by the main config and its profiles, resolves method ids, and checks discovered method directories.
  Explicit paths already found during directory scans are counted once. `--json` emits a versioned report
  schema with only a config basename, status/counts and platform; it omits warning text, configured paths,
  and typed text. The new JSON mode and editing-key replay checks await the next CI run.
- **Configuration and method-source checks:** duplicate profile names and duplicate application rules are
  rejected case-insensitively. `config check` validates explicit method paths and resolves method IDs in the
  base configuration and profiles. Duplicate valid method IDs fail closed instead of selecting by filename
  order; a profile can choose a custom ID or explicit method path and replaces the base method source.
- **Safer settings writes:** settings are saved through a unique `create_new` temporary file, synced before
  replacement, and are mode `0600` on Unix. Collision retries support concurrent writers; short temporary
  names support long config filenames. The allocator skips a temporary candidate that matches the chosen
  destination name, so it cannot expose a partial document even when a user picks a generated temp name.
  Candidate comparison is ASCII case-insensitive, covering case-insensitive Windows/macOS volumes as well
  as an exact basename match. This prevents following a pre-created `.tmp` symlink and avoids exposing
  newly written config contents to other local users.
- **CLI/parser resource and correctness hardening:** configuration, method and policy documents are capped
  at 1 MiB and 2,048 syntactic items (tables, assignments and array elements), bounding parser work and
  allocations; TOML nesting is capped at 64. Transcript files and `type --stdin` are capped at 64 MiB;
  batch validation stays capped at 1 MiB. Methods directories are limited to 256 TOML files and 4,096
  entries, and directory iteration errors are reported instead of silently skipped. The browser playground
  validates Host authorities strictly (including bracketed IPv6 and decimal `u16` ports), avoiding malformed
  authorities being normalized into an allowed origin. HTTP parsing requires CRLF request lines with exact
  spacing, and rejects duplicate Origin headers, non-token header names and non-decimal Content-Length values. Benchmark `--iters` is bounded; unknown method/style/
  Unicode values are errors. The JSONL reader validates number syntax, surrogate pairs and duplicate object
  keys with a 1 MiB document limit.

### Test inventory

| Layer | Count | Notes |
|---|---|---|
| Unit tests (`src/`) | 304 | core 87, session 56, methods 51, configuration 35, FFI 21, CLI 54. Counted from the `#[test]` attributes in the source at this head; CI runs the suite on Linux, Windows and macOS. |
| Settings app unit tests | 15 | Includes bounded settings-file reads, save-preservation, atomic writes under concurrent writers, private Unix file mode, symlink safety, long-filename and temporary/destination-collision regression coverage, and the 64 KiB live-preview work bound. |
| Integration tests (`tests/`) | 62 | configuration 21 (incl. seeded reader robustness 2), session 8, core 29 (transcripts 7, inventory 6, property 5, orthography 4, spec equivalence 3, fuzz smoke 2, M24 no-text-in-logs scan 2), methods 4 (incl. seeded loader robustness 2) |
| Transcript tests | 4 suites, 1,685 rows | one file per method in `crates/drakey-core/tests/data/` |
| Property tests | 5 | determinism, bounded growth, backspace unwind, style invariance, English passthrough |
| Spec (data path) tests | 3 | every transcript row replayed through `MethodSpec`; rule coverage; no duplicate rules |
| Method file tests | 4 | every built-in method has a file that describes it exactly; every transcript row types the same through the file |
| Session tests | 52 unit + 8 integration | capabilities, secure fields, inline and preedit modes, the surrounding-text guard, the per-application rules, text expansion in a preedit window, the restore of the last word, a host simulation |
| Fuzz smoke tests | 2 | 20k deterministic random keys per method: host buffer stays in sync, word stays bounded |
| Inventory tests | 6 | the generated Vietnamese inventory: the exact count, the round-trip through NFC/NFD, the word model and the method layer |
| Orthography tests | 4 | 40 real syllables validate, 8 impossible ones rejected, 20 words round-trip |
| FFI tests | 21 | ABI version, typing over the ABI, the session over the ABI, the restore over the ABI, the session status, the application policy, the application rules, null-pointer safety |
| CLI unit tests | 52 | JSON grammar and Unicode escapes, strict replay expectations, effect normalisation, bounded batch and file reads, method-directory limits and duplicate-ID refusal, config method-source resolution, strict playground HTTP parsing, percentiles, option errors, settings paths and text-expansion file checks |
| Configuration tests | 35 unit + 21 integration | the shipped file, settings, rules, duplicate-name rejection, rules applied to a session, profiles, refused files, text-expansion schema/entries |
| CLI integration (CI) | 33 named checks | Covers `check` ×4 methods, character and Backspace/Escape transcript replay, benchmark iteration/p99 and JSON, `type` JSON/stdin/NFD, batch validation text/JSON, privacy-safe text/JSON diagnostics, method/config/profile, macros, server E2E, and `--version`. `cli-config-method-sources` runs a 13-command E2E script for custom IDs, missing references, diagnostics, and duplicate-ID refusal; its output is captured in the bounded CI report artifact. |

Behaviour evidence, with the exact inputs and limits, is in
[`evidence/phase-1/engine.md`](evidence/phase-1/engine.md). All of it runs on three operating systems in CI. There is no platform-specific test yet, because there
is no platform adapter yet.

---

## 2. What does **not** exist (deliberately, per the plan)

| Planned | Status | Blocked by |
|---|---|---|
| Windows TSF adapter (T-110/T-111) | Not started | Needs a Windows machine for COM/TSF work and on-device evidence; cannot be validated in this sandbox |
| macOS IMK shell (T-112) | Not started | Same |
| Fcitx 5 / IBus engines (T-113/T-114) | Not started | Same |
| `drakey-session` (capabilities, secure fields) | Done: the crate exists, the policy is implemented and the C ABI exposes it | The per-app *method* selection and the profile system still need `drakey-config` |
| Method files as TOML data (T-104, T-104b) | Done for the shipped methods: `drakey-methods` reads a file, checks it and builds a `MethodSpec`; `data/methods/*.toml` describes the four built-ins | The schema covers the rule kinds the engine has and the whole condition set of [08 §3.2](08-spec-methods.md) (`when`, with `all`/`any`/`not` to depth 4); a condition the engine cannot express is a load error |
| `drakey-config` (profiles, per-app) | Done for schema 1: the file holds engine settings, per-application rules, and named profiles; top-level and profile method IDs resolve under `method_dir` or the implicit `<config_dir>/methods/` (T-109b) | No migration chain yet (only schema 1 exists); per-app method overrides remain built-in-only |
| Dictionary / learning / suggestions | Not started | Post-1.0 (ADR-0008) |
| Plugins (WASM) | Not started | Post-1.0 (ADR-0010) |
| Installers, signing, updates | Not started | Phase 2+ |

---

## 3. Deviations from the plan (and why)

| Plan said | Reality | Reason |
|---|---|---|
| Edition 2024, resolver 3 | Edition 2021, resolver 2, MSRV 1.75 | Wider toolchain compatibility for contributors and CI images; nothing in the design needs 2024 |
| Methods are TOML data from day one (ADR-0006) | Methods **are** rule lists (`spec::Rule`) interpreted by one engine. The lists exist twice: as Rust constants (`Method::spec()`) and as data files (`data/methods/*.toml`); a test proves the two are equal | Keeps Phase 1 dependency-free. `Method::spec()` and `Engine::from_spec()` are the seam: the loader only has to build a `MethodSpec`, not change the engine |
| The `toml` crate for method files | A dependency-free reader for the subset the schema needs | The workspace policy is zero external crates ([06 §4](06-rust-stack-and-licenses.md)); a method file must never be able to pull code in, and the reader is ~600 lines with its own tests |
| `serde`/`toml`/`unicode-normalization` in v1 | Not needed yet | Zero-copy composition table makes normalization unnecessary for NFC output. The NFD output form and the NFC comparison of the host's text use a conversion that covers the Vietnamese repertoire only, in `drakey-core::unicode`; a general normalizer needs `unicode-normalization`, which the zero-dependency policy forbids for now |
| C ABI with `DrakeySession`/`DrakeyHost` and JSON effects | The engine *and* the session are exposed, returning engine-owned UTF-8; no JSON | No adapter exists yet, so the effect set is kept small: the session emits one effect per key. The header is versioned and the change is additive, so `drakey_abi_version()` stays 1 |
| Slack/UniKey behavioural oracle before committing semantics | Not yet recorded | Requires a Windows/macOS machine and native input capture; the engine documents provisional repeat/backspace policies instead |

**Provisional semantics — do not ship as "matches UniKey":**

1. Repeating a modifier cancels it and emits the repeated key literally (`ass` → `as`, `aww` → `aw`,
   `ddd` → `dd`).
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
cargo test --workspace            # unit + transcripts + properties + FFI + method files
cargo run -p drakey-cli -- type --method telex vieejt     # → việt
cargo run -p drakey-cli -- check crates/drakey-core/tests/data/telex.tsv
cargo run -p drakey-cli -- method check data/methods/telex.toml
cargo run -p drakey-cli -- type --method-file data/methods/telex.toml vieejt
cargo run -p drakey-cli -- apps data/apps/preedit.toml
cargo run -p drakey-cli -- config check data/config/drakey.toml
cargo run -p drakey-cli -- config show data/config/drakey.toml
cargo run -p drakey-cli -- macros check data/macros/example.toml
cargo run -p drakey-cli -- type --macros data/macros/example.toml 'vn.'   # → Việt Nam.
cargo run -p drakey-cli -- type --config data/config/drakey.toml vieejt
cargo run -p drakey-cli -- type --nfd vieejt                     # → vie\u0302\u0323t
cargo run -p drakey-cli -- bench
cargo run -p drakey-cli -- validate việt                  # → valid
```

CI runs: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace --all-targets`, `cargo doc --workspace --no-deps` (all with `-D warnings`), the
CLI (`check` per method, `replay`, `bench` with a 5 ms p99 gate, `type --json`, `bench --json`,
`--version`, `method check`, `type --method-file`, `apps`, `config check`, `config show`,
`macros check`, `type --macros`, `type --nfd`) and an MSRV check on
Rust 1.75, on `ubuntu-latest`, `windows-latest` and `macos-latest`. Green run recorded in
[`evidence/phase-0/ci-green.md`](evidence/phase-0/ci-green.md).

---

## 5. Known limitations (stated, not hidden)

- **No real-world input test yet.** No OS adapter means no proof that the engine behaves inside a real
  text field; that is Phase 1's remaining risk and it is a hardware-bound task.
- **Orthography is approximately right, not verified against an oracle.** Tone placement, `gi`/`qu`,
  `ươ`, casing and the special `oa/oe/uy` styles are covered by tests written from the published rules,
  but there is no UniKey transcript comparison yet (T-116/T-117).
- **Nucleus inventory is curated, not exhaustive.** Rare clusters can be rejected by
  `is_valid_syllable`; the list is in one place and easy to extend.
- **English passthrough is not handled (M4 is a documented non-goal for the MVP).** Telex and Simple
  Telex compose 52–55 % of common English words (model measurement,
  [evidence](evidence/phase-1/passthrough.md)); M4 needs ≤ 0.5 %. Fixing it needs a word list, which
  the MVP scope excludes. The owner decided this on 2026-12-14; the measurement stays as evidence and
  the engine behaviour is unchanged.
- **Newer config schema: defaults and a warning (ADR-0012, owner decision 2026-12-14).** Implemented for
  the configuration file. Open gaps against ADR-0012 and [05 §10](05-architecture.md):
  (a) ADR-0012 says unknown keys are ignored; the reader refuses them, so a typo is caught. Kept as
  written in the code until the owner decides; (b) a corrupt file reads as defaults with a `.broken`
  copy: not implemented; (c) no migration chain exists yet (only schema 1). Method files of a newer
  schema are refused, not read with defaults, because a method has no meaningful default; the `apps`
  policy file (`drakey-session`) reads a newer schema as the defaults too: the CLI prints the warning, but
  the C ABI has no warning channel, so a host gets the defaults without a message (open).
- **CodeRabbit review on `1bab428` and `dea0dd4`: triaged.** Fixed: a leading `..` in a config path is kept
  rather than popped (`resolve_against`); a rule change closes an open preedit only when it changes the
  mode, the method or the enabled flag (`apply_rules`, commit `a178eaa`, with a regression test); reset and
  secure input clear an open window. Disputed: `circumflex` on `a` is a Vietnamese letter (â), so the
  loader is right to accept it (test `circumflex_on_a_loads_because_a_takes_it`). Not a defect: `display()`
  on file names is used for messages only; the path itself stays a `PathBuf`. The `expect` in an FFI queue
  path was removed with the queue; the one-effect-per-call invariant holds (checked by the session's random
  sequence test, not by the type). CodeRabbit's automatic check is skipped for this open-source repository
  ("manual review required"). The fresh `/coderabbitai review` request (PR comment 7737084229) did not
  start a review: the connected review connector returned a code-review usage-limit message. No new
  CodeRabbit review is available for this revision; a maintainer-triggered review remains outstanding.
- **CodeRabbit review 6333124010 on `dea0dd4`: triaged in `da36922`–`1b10e66`.** Fixed: a token that would
  roll over is committed before the key in preedit mode, so the window is not dropped (`Engine::would_roll_over`);
  a NUL key ends the word and never reaches the engine; a rule that disables the engine closes the open token;
  a replaced app policy re-applies the rules; an unchanged option set keeps an open VIQR escape; the C ABI
  reports the last effect kind (`drakey_session_effect_kind`) and clears it on a rejected call; the newer schema
  is read before a full parse in both loaders; a non-string `reason` is refused; a profile that names a method
  file does not inherit the method id; the method id rule is shared with the loader; `method_file` plus `method`
  at top level is valid (the shipped file uses it); `passthrough_eval.py` exits on an empty word list; the spec's
  condition table matches the loader; `shape_absent_for = true` in the spec example. Not reproduced: the
  `session/lib.rs:489` item (`before` is read before the mutation, as the design requires). Open, owner decision:
  the newer-schema path for a file the reader cannot parse (TOML dates), and ADR-0012 unknown keys.
  Not fixed by choice: the `drakey_session_surrounding_text` signature stays void; its effect is kept for
  `drakey_session_effect_kind`, since changing the C ABI is an owner decision (one effect per call).
- **CodeRabbit review on `7fce891`–`640374d`: triaged.** Fixed in the TOML reader: a scalar or inline table
  cannot gain children (`a = 1` then `[a.b]`); a header cannot name a key that already holds a value, in either
  order; a header or `[[array]]` header cannot reopen a table created by dotted keys (`a.b = 1` then `[a]`, which
  TOML forbids). Dotted keys under a header table and a header under a different parent stay valid. Tests:
  `a_value_cannot_gain_children_and_a_key_cannot_parent_a_table`,
  `a_table_made_by_dotted_keys_cannot_be_reopened_by_a_header`, `a_header_may_name_a_parent_after_its_child`.
  Also fixed: a preedit is no longer checked against the text around the caret (`5319db4`); the rollover
  data loss in `tools/simulate.py`. Fixed later (review thread `DthAn`): the surrounding text of a host
  is kept raw, and a deletion counts the host's own code points. The count is found by matching the
  host's tail against the engine's text; when no count matches, the token is dropped and nothing is
  deleted. Restoring a word uses the same rule. A host that keeps decomposed text (`á` as `a` plus
  U+0301) is therefore edited with the right count. Tests: `a_decomposed_host_is_edited_with_its_own_code_points`
  and the corrected restore expectation (2 code points, not 3). Open, owner decisions: the
  rollover-passes-key-uncomposed behaviour and the C ABI one-effect-per-call rule.
- **CodeRabbit review on `dc6cb55`: triaged in `092d804`–`9d44a94`.** Fixed: a doubled VIQR escape passes through
  in `tools/simulate.py` (it returned nothing); the evidence docs now list each workflow's real triggers and the
  limits of the M24 scan and the dependency check; a method file or method directory with a non-UTF-8 name is
  loaded under its own name (the lossy string had renamed it). The macOS run refuses such names, so that test
  is skipped there. The `fmt` comment is written only by the run for the current head (narrowed, not atomic).
  Fixed later (`kl3`): an escaped letter follows the same token limit as any key. A full token is closed
  before the literal, in the engine, in `tools/simulate.py` and in the session's preedit rollover. Test:
  `an_escaped_literal_is_bounded_by_the_token_limit`, `a_full_preedit_word_is_committed_before_an_escaped_literal`.
  The owner confirmed this contract on 2026-12-15. Fixed (`kly`), owner decision applied: only the
  canonical built-in ids (`telex`, `simple-telex`, `vni`, `viqr`, any case) are built-in. The alias
  `t_elex` (and `simpletelex`, `simple_telex`, `Simple Telex`) is no longer Telex; it is an ordinary method
  id that a method file can define. This is a breaking change for anyone who used those spellings. The CLI,
  the playground, the configuration and the method loader use the same parser.
- **Insert and append `text` takes exactly one Vietnamese letter.** [08 §3.4](08-spec-methods.md) refuses a
  `text` only above 8 characters, so 2–8 character texts are allowed by the spec and refused by the loader
  (`'text' must be one Vietnamese letter`). The engine's insert holds one base and one shape, so a longer
  text needs an engine change. Stricter than the spec, and not yet decided by the owner.
- **Benchmarks:** the CLI microbenchmark was run on GitHub-hosted Linux runners, not reference hardware.
  The fresh paired A/B run uses the exact pre-product-change source SHA and records the runner, workload,
  medians, spread, best values and negative signal in
  [`evidence/phase-2/bench-fresh-2026-12-15.md`](evidence/phase-2/bench-fresh-2026-12-15.md). It does not
  satisfy the target-device latency gate ([20 §5](20-criteria.md)).
- **Telex `w` after a consonant with no vowel stays literal** (`rw` is `rw`, not `rư`). The spec
  ([08 §2](08-spec-methods.md)) makes `w` a `ư` only when it is standalone; whether `rw` should give
  `rư` is a decision for the spec, not a bug fix. The corpus avoids the case (`ruwngf` for `rừng`).
- **The FFI panic paths are caught, but no test forces a panic.** The `catch_unwind` arms in
  `drakey-ffi` are not exercised; a test would need a test-only panic hook in production code.
- **The CI failure at `a665add` has no confirmed root cause.** The annotations carried only a blank
  tail and the job logs were not retrievable. The method-file checks were rewritten and the next
  commits passed on all three systems; the cause was not isolated.
- **Review findings (CodeRabbit on `6250c5a`, 21 findings).** Fixed in code, each with a regression
  test: the `--method` precedence (`cli`); the TOML nesting bound (`methods`); the model's pass-through
  key; the repeat-to-cancel text; NFD/NFC of `đ` and the canonical mark order (`core`); uppercase rule
  keys, `shape = "auto"` choosing the rightmost vowel, and the impossible `double` and fixed-shape rules
  (`methods`); empty `[[rule]]` headers, interleaved `[[profile]]` entries and duplicate inline keys
  (`toml`); and the preedit findings in `session`: Escape commits the typed keys, the window shows the
  whole word, a method change commits the open preedit, and clearing rules removes only the entries they added, and a session created disabled stays
  disabled without a rule. These fixes are verified by CI only; see the limitation below.
  A mode change from `set_capabilities`, `set_inline_edit` or `set_app_policy`, a rule change, a
  focus change, and a reset, secure-input change or app text change that closes an open preedit now
  return the effect they owe in the same call. The earlier queue, which could deliver a commit after
  the caret had moved, is removed. A closed preedit is cleared with `Preedit` of empty text, the same
  as backspace to an empty word; the `ClearPreedit` effect in [05 §5](05-architecture.md) is not in
  the code. Every session operation returns at most one effect, which is what the one-slot C ABI
  carries; a session test checks this over a seeded run of 5 000 operations. The void FFI calls record
  their outcome as `drakey_session_focus_out` does, so the host reads it through the same getters.
  Also fixed: clearing rules commits the open preedit before the mode changes; a rule that stops
  asking for a preedit leaves the list; a rule no longer takes over an entry of the user's policy.
  Not verified: no host adapter exists in this repository, so whether a host clears its window on an
  empty `Preedit` is untested.
- **Phase 0 items not done here.** The workspace has six crates, not the nine in T-002: `charset`,
  `dict` and `suggest` belong to later phases, and empty placeholders would add no behaviour, so they were
  not created. CI now tests Ubuntu, Windows x64, Windows ARM64 and macOS; all four root test runners passed
  the fresh blocking matrix in run `49556172287`. Cross-target checks compile Windows x86/ARM64 and macOS
  x64/ARM64, but do not replace execution on those systems. The decisions D1–D7 in [21](21-open-decisions.md) are not
  recorded: they need the owner. No maintainer or code owner is named, so `CODEOWNERS` is not set up.
- **Supply chain.** The `deny` workflow audits the portable root graph by category (licences, bans, sources,
  advisories). The independent settings workspace has a separate workflow configured to generate its lockfile
  and run the same `deny.toml` policy; that job has not yet completed successfully on this revision. The
  project crates are `publish = false`; no crate is published.
- **Corpus semantics are checked by hand, not by an oracle.** Each row's expected text is written from the
  standard spelling of the word; the engine and the Python model are checked against it.

- **CI is the only compiler in the authoring environment.** The sandbox had no Rust toolchain and no
  crates.io access, so every build result here comes from GitHub Actions; local developer experience is
  unverified.

---

### Text expansion (F-28) and restore last word (F-13): acceptance

| Criterion | Status |
|---|---|
| A word that ends with a break key is replaced in one edit, the break key included | Met: engine tests; inline and preedit session tests |
| Keys match exactly and case-sensitively; an escaped key never matches | Met: engine and core macro tests |
| A disabled engine expands nothing | Met: engine test |
| A bad file (key, text, duplicate, unknown field, schema) is refused, with the name of the problem | Met: `drakey-core` and `drakey-config` macro tests |
| The restore needs the host's text, and refuses without it | Met: session tests (no text, changed text) |
| The restore never removes text it did not write | Met: changed-text refusal test; C ABI test |
| The CLI reads and applies the file, in CI | Met: `cli-macros-check`, `cli-macros-type` (`ci.yml`) |
| A hotkey for the restore, and the platform adapters that call it | Not done: no adapter and no hotkey exist yet (F-13 needs both) |
| The C ABI and the session file loader for expansions | Not done: `Session::set_macros` exists; no C entry point or loader yet |
| Expansions in `config.toml` | Deliberately not done: adding a configuration key is the ADR-0012 unknown-key decision, which is the owner's |

Benchmarks for this change, and the open baseline decision: [`evidence/phase-2/bench-baseline.md`](evidence/phase-2/bench-baseline.md).

Design notes. A macro uses the keys typed, not the composed word, so a method's composition does not decide
whether it fires. A macro key is decided at the break, so a macro key that is also a method's modifier is
still an expansion when it is the whole word. Letters only: a digit key (VNI) is never a macro key.

---

## 6. Next tasks (in order)

1. `T-110` Windows TSF walking skeleton (needs hardware; the largest remaining unknown).
2. `T-116` differential harness against `bamboo-core` (dev-dependency) plus the recording tool.
3. `T-006` corpus generator: full syllable inventory from the letter model, not hand lists. The
   generated *character* inventory exists (`crates/drakey-core/tests/inventory.rs`); the syllable
   inventory and the English corpus do not.
4. `T-201` migration chain (ADR-0012): the schema is still version 1, so the chain would be empty. Add
   it when the first schema change is decided, as pure functions, with a test per step.
5. Phase 0 exit criterion 1 names a `windows-11-arm` runner. Repeated historical runs and the fresh
   blocking matrix in `49556172287` passed; keep the runner blocking.
6. Owner decisions still open: D1–D7 ([21](21-open-decisions.md)); ADR-0012 unknown keys (refused in code,
   ignored in the ADR); the `insert` text length (one letter in code, up to 8 in the spec); the C ABI
   one-effect-per-call and the policy warning channel; `rw` (the spec's `insert` rule); the human merge.
7. Adapters need hardware: TSF, IMK, IBus/fcitx5, the 25-app matrix, reference latency and RAM, the M26 typing test.
