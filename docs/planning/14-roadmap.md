# 14 — Roadmap: phases, milestones, PR-sized tasks

**Status:** Draft · **Date:** 2026-12-13 · **Depends on:** [20-criteria](20-criteria.md), [21-open-decisions](21-open-decisions.md)

Sequencing rule: **de-risk first, then correctness, then reach.** Platform integration is the riskiest
unknown (it cannot be tested in this sandbox), so thin "walking skeletons" for all three OSes are built
early, before the engine is polished. Nothing ships on a platform whose skeleton has not been proven by
a human on device.

Effort is expressed as **PRs**, not dates. A PR is small: ≤ ~400 changed lines of hand-written code,
one concern, tests included, docs updated.

---

## Historical progress snapshot (2026-12-13)

This table records the state on that date and is not the current status. Use [22-implementation-status.md](22-implementation-status.md) for the live implementation inventory and [evidence/ga-readiness.md](evidence/ga-readiness.md) for the current release-gate assessment.

| Task | State | Evidence |
|---|---|---|
| T-002 workspace + lints (partial: 5 of 9 crates) | ✅ | `Cargo.toml`, `clippy.toml`, `crates/*` |
| T-003 CI matrix (Ubuntu/Windows/macOS; fmt, clippy, test, doc, MSRV, CLI) | ✅ (`cargo-deny` runs in `deny.yml`; `cargo-audit` is covered by its advisories check; the Windows arm64 and macOS Intel legs are not added) | `.github/workflows/ci.yml`, `deny.yml` |
| T-004 CLI replay tool | ✅ | `drakey-cli type/check/bench/validate` |
| T-005 golden transcripts (1,685 rows across 4 methods; ≥200 per method) | ✅ (meets the 600 target) | `crates/drakey-core/tests/data/*.tsv` |
| T-009 evidence convention | ✅ (folder + template) | `docs/planning/evidence/README.md` |
| T-101 core types | ✅ | `crates/drakey-core/src/{letter,tone,syllable}.rs` |
| T-102 validation + property tests | ✅ (approx.) | `syllable.rs`, `tests/properties.rs` |
| T-103 tone placement old/new + `gi`/`qu` | ✅ | `syllable.rs` tests |
| T-105 Telex | ✅ (200 rows; the plan asks for 200) | `tests/data/telex.tsv` |
| T-106 Simple Telex / VNI / VIQR | ✅ | `tests/data/*.tsv` |
| T-107 composition state machine (inline only) | ✅ | `engine.rs` |
| T-108 backspace/escape/repeat (provisional policies) | ✅ | `engine.rs` tests |
| T-115 fuzz harness | ⚠️ property tests and a deterministic random-key soak; a release-mode soak runs in CI (1 M steps per method, seed from the run id). No `cargo-fuzz`, and the soak runs for well under the planned 10 minutes | `tests/properties.rs`, `tests/fuzz_smoke.rs`, `.github/workflows/fuzz.yml` |
| T-104 TOML method loader | ✅ (schema with the full condition set of 08 §3.2, T-104b; the tie rule of 08 §3.4) | `crates/drakey-methods`, `data/methods/*.toml` |
| T-109 session/capabilities | ✅ (crate, policy and C ABI; a per-app method is still a built-in method only) | `crates/drakey-session`, `crates/drakey-ffi` |
| T-201/T-202 configuration file and per-app rules | ✅ (schema 1, with named profiles; a newer schema is read with defaults and a warning, ADR-0012; `method_dir` and the implicit `<config_dir>/methods/` (T-109b) list, check and supply method ids; no migration chain yet) | `crates/drakey-config`, `data/config/drakey.toml` |
| T-001 repo hygiene | ⚠️ `GOVERNANCE.md`, `CODE_OF_CONDUCT.md`, issue and PR templates added; the owner and the conduct contact are not named (open) | repository root, `.github/` |
| T-008 licence audit | ✅ no third-party code or crates; `THIRD-PARTY-NOTICES.md` says so | `THIRD-PARTY-NOTICES.md`, `deny.toml` |
| T-210 diagnostics bundle | ⚠️ `drakey diagnose` (text-free report: versions, platform, self-test, config and method files); the duplicate-IME detection needs an OS adapter | `crates/drakey-cli/src/main.rs` |
| Unicode output forms (09 §2) | ✅ (NFC and NFD, and the shaped base is composed with its tone) | `crates/drakey-core/src/unicode.rs` |
| Deletion invariant (07 §10) | ✅ (the count is in code points, the prefix is found by grapheme cluster) | `crates/drakey-core/src/unicode.rs`, `crates/drakey-session` |
| Generated character inventory (09 §6) | ✅ | `crates/drakey-core/tests/inventory.rs` |
| T-110…T-114 platform skeletons | ❌ hardware-bound | — |
| T-116/T-117 oracle + evidence | ❌ hardware-bound | — |

Nothing here is a phase exit: Phase 0 still needs the decisions (T-010) and the docs review; Phase 1
still needs the platform skeletons and the oracle comparison.

---

## Phase 0 — Foundations (no user-visible product)

**Goal:** make the repository a place where an AI agent can work safely and a human can review quickly.

**Scope / tasks**

| ID | Task | PR(s) | Deps |
|---|---|---|---|
| T-001 | Repo hygiene: `README`, `CONTRIBUTING`, `SECURITY`, `GOVERNANCE`, `CODE_OF_CONDUCT`, issue templates (no sensitive-data requests) | 1 | — |
| T-002 | Workspace skeleton: 9 empty crates (core, methods, charset, dict, suggest, config, session, ffi, cli) + `deny.toml` + `rust-toolchain.toml` + lint config (`clippy`, `rustfmt`, `forbid(unsafe_code)` in core) | 1 | — |
| T-003 | CI matrix: ubuntu ×3, windows x64/x86/arm64 build, macOS arm64/intel build; fmt, clippy, test, `cargo-deny`, `cargo-audit` | 2 | T-002 |
| T-004 | `drakey-cli` replay tool: read a transcript (JSONL), run a method stub, print effects | 1–2 | T-002 |
| T-005 | Golden-transcript harness + 50 seed cases (from this spec's tables) | 1 | T-004 |
| T-006 | Corpus generator: full syllable inventory, case matrix, English list | 1 | T-002 |
| T-007 | Benchmark harness skeleton + baseline procedure doc (incl. how to measure UniKey) | 1 | T-004 |
| T-008 | Licence audit of all candidate crates + data; `THIRD-PARTY-NOTICES` generation | 1 | T-002 |
| T-009 | Evidence folder convention (`docs/planning/evidence/`) + recording templates for native tests | 1 | — |
| T-010 | Resolve open decisions D1–D7 with the owner ([21](21-open-decisions.md)) | — | — |

**Outputs:** green CI on three OSes, empty-but-real workspace, harnesses, decisions closed.

**Tests:** CI itself is the test (must be observed green on all runners).

**Exit criteria (all must hold):**
1. CI green on `ubuntu-latest`, `windows-latest`, `windows-11-arm`, `macos-latest` with the skeleton.
2. `cargo-deny` enforces the licence allowlist; zero forbidden licences.
3. Golden harness fails when a known-bad expectation is inserted (negative test).
4. D1–D7 resolved and recorded in [21](21-open-decisions.md).
5. A human has reviewed and merged this documentation PR.

**Risks:** runner availability for `windows-11-arm` (mitigate: allow that job to be non-blocking until
proven); macOS build minutes.

---

## Phase 1 — Core engine + walking skeletons (the risk burn-down)

**Goal:** prove the hardest technical bets with the least code: (a) our engine can match Vietnamese
orthography, (b) a Rust TSF text service types in real Windows apps, (c) IMK and fcitx5 can host the
core.

**Scope**

| ID | Task | PRs | Deps |
|---|---|---|---|
| T-101 | `drakey-core` types: `KeyEvent`, `Effect`, `Token`, `Syllable`, diffing | 2 | T-002 |
| T-102 | Validation engine (onsets/rimes/codas) + property tests | 2–3 | T-101 |
| T-103 | Tone placement (old/new) + `gi`/`qu` + tests | 1–2 | T-101 |
| T-104 | Method loader + schema validation + conflict detection | 2 | T-101 |
| T-105 | Telex rules + ≥ 200 conformance cases | 2 | T-104 |
| T-106 | Simple Telex, VNI, VIQR(+*) rules + corpora | 3 | T-105 |
| T-107 | Composition state machine (inline + preedit) + effects | 3 | T-101, T-105 |
| T-108 | Backspace/Escape/repeat-to-cancel + recorded-policy decision | 2 | T-107 |
| T-109 | `drakey-session` capabilities + degradation paths | 2 | T-107 |
| T-110 | **Windows walking skeleton**: DLL exports, class factory, profile registration tool, commits raw keys, test in Notepad/Chrome | 4–5 | T-002 |
| T-111 | **Windows TSF real integration**: key sink, edit sessions, composition/commit, compartments, password detection | 4–6 | T-110, T-109 |
| T-112 | **macOS walking skeleton**: IMK app that commits raw keys, Info.plist, manual test | 3 | T-002 |
| T-113 | **Fcitx 5 walking skeleton**: C++ facade + C ABI stub, commit raw keys, manual test on KDE/GNOME | 3 | T-002 |
| T-114 | **IBus walking skeleton**: zbus engine that commits raw keys, component XML, manual test on GNOME | 2–3 | T-002 |
| T-115 | Fuzz harness for core (arbitrary keys/methods) | 1 | T-107 |
| T-116 | Differential oracle vs `bamboo-core` (dev-dep) on the corpus | 1–2 | T-105 |
| T-117 | Phase 1 evidence: recordings on Windows/macOS/Linux + agreement numbers | — | T-111…T-116 |

**Explicit non-goals:** candidates, dictionary, settings UI, installers, Linux/macOS productisation.

**Tests:** golden transcripts (≥ 600), property tests (idempotence, bounded output), fuzz (10 min in CI),
differential agreement report, manual evidence per OS.

**Exit criteria:**
1. Telex/Simple Telex/VNI/VIQR pass their conformance corpora on all three OS adapters.
2. Core→adapter path types Vietnamese correctly in Notepad, Word, Chrome, VS Code (Windows, recorded).
3. ≥ 99 % agreement with recorded UniKey transcripts, with every disagreement explained in a doc.
4. ADR-0005 review: either "own core confirmed" or "switch to bamboo-core backend" decided with numbers.
5. No panic in 24 h of fuzz; no unbounded memory growth.
6. macOS and fcitx5/IBus skeletons commit raw keys in a real app on real hardware.

**Risks:** TSF complexity, IMK packaging, fcitx ABI. Mitigation: skeletons first, evidence-driven.

---

## Phase 2 — Windows alpha → beta (first shippable product)

**Goal:** a Windows release a Vietnamese user can live with.

| ID | Task | PRs | Deps |
|---|---|---|---|
| T-201 | `drakey-config` schema v1 + migration framework + tests | 2 | T-002 |
| T-202 | Per-app rules (match executable, enable/disable, method override) | 2 | T-201, T-109 |
| T-203 | Inline-safety checks (surrounding text verification, abort token) | 2 | T-202 |
| T-204 | TSF candidate/reading UI placeholder + status/language-bar item | 2 | T-111 |
| T-205 | 32-bit DLL + per-arch registration + WOW64 install logic | 2 | T-111 |
| T-206 | Installer (per-user + machine-wide), uninstall, repair, `InstallLayoutOrTip` | 3 | T-205 |
| T-207 | Portable ZIP + first-run experience (no admin path) | 1 | T-206 |
| T-208 | Dependency-free settings CLI (show/set/check/preview; preserve config and validate writes) | 1 | T-201 |
| T-209 | Tray icon + toggle + "add current app to rules" | 2 | T-208 |
| T-210 | Diagnostics bundle (text-free) + duplicate-IME detection warning | 1 | T-208 |
| T-211 | App compatibility matrix run #1 (25 apps) + fixes | 3–5 | T-206 |
| T-212 | Performance measurement #1 (latency, RAM, startup) vs targets | 1 | T-206 |
| T-213 | Code signing (Authenticode) + reproducible build pipeline | 2 | T-206 |

**Exit criteria (Windows beta):**
1. Clean install on Windows 11 x64 and Windows 10 x64; type immediately after install without reboot
   (apps started before install may need restart — documented).
2. 25-app matrix: zero lost/duplicated keystrokes, zero host crashes.
3. p99 added latency ≤ 8 ms, private RAM ≤ 4 MB per host process, idle CPU 0 % (measured, recorded).
4. Uninstall leaves no registry TIP entries, no profiles, no leftover files (verified by script).
5. 32-bit app test passes (a real 32-bit editor).
6. Settings changes apply without restart.
7. No text in logs (scan test).

---

## Phase 3 — Linux (fcitx5 + IBus productisation)

| ID | Task | PRs | Deps |
|---|---|---|---|
| T-301 | fcitx5 facade complete: preedit, commit, delete-surrounding, surrounding text, config | 3 | T-113 |
| T-302 | IBus engine complete: D-Bus surface, capabilities, lookup table placeholder | 3 | T-114 |
| T-303 | Shared config read + per-app rules on Linux | 2 | T-201 |
| T-304 | Packaging: deb, rpm, Arch PKGBUILD, AppStream metainfo, icons | 3 | T-301, T-302 |
| T-305 | Wayland/X11 test matrix (GNOME, KDE, Sway; GTK3/4, Qt5/6, Chromium, terminals) | 4 | T-304 |
| T-306 | Documented limitations (terminals, Electron flags, GNOME Fcitx popups) | 1 | T-305 |
| T-307 | Performance measurement on Linux | 1 | T-304 |

**Exit criteria:** install from package on Ubuntu 24.04+GNOME and Fedora+KDE; type correctly in Firefox,
Chrome, VS Code, LibreOffice, terminal (with documented caveats); no daemon crash in 8 h soak test;
`fcitx5-diagnose` shows a healthy addon; no Flatpak claims made.

---

## Phase 4 — macOS productisation

| ID | Task | PRs | Deps |
|---|---|---|---|
| T-401 | IMK controller complete: inputText/handleEvent, marked text, replacementRange | 3 | T-112 |
| T-402 | Candidate panel / status menu / input-mode list (Telex, Simple Telex, VNI, VIQR) | 3 | T-401 |
| T-403 | Secure input + password field behaviour verified and documented | 1 | T-401 |
| T-404 | Swift settings window (or shared Rust settings via C ABI) + login item-free design | 2 | T-401 |
| T-405 | Universal binary packaging, Developer ID signing, notarisation, stapling, `pkg` with non-relocatable component | 3 | T-403 |
| T-406 | App compatibility matrix (TextEdit, Safari, Chrome, Xcode, Slack, Terminal, secure fields) | 3 | T-405 |
| T-407 | Performance measurement on Apple Silicon + Intel | 1 | T-405 |

**Exit criteria:** notarised pkg installs to `/Library/Input Methods`, appears in Input Sources after
login, types correctly in the matrix, composes nothing in password fields, no Accessibility permission
requested, uninstaller removes the bundle and user data on request.

---

## Phase 5 — 1.0 hardening and release (all platforms)

| ID | Task | PRs |
|---|---|---|
| T-501 | Soak tests (24 h per OS), crash/panic counters, memory leak checks | 2 |
| T-502 | Accessibility pass (keyboard nav, screen reader labels in settings/candidates) | 2 |
| T-503 | Documentation set: user guide (vi/en), troubleshooting, privacy statement, threat model | 3 |
| T-504 | Release automation: versioning, changelog, artefacts, checksums, SBOM, signed manifests | 2 |
| T-505 | Rollback/recovery: previous-version installer, config backup, safe-mode start | 2 |
| T-506 | Independent security review of FFI boundaries and update path | 1 |
| T-507 | 1.0 release candidate + public beta feedback round | 2 |

**1.0 exit criteria:** see [20 §3](20-criteria.md). Windows GA; Linux GA (deb/rpm/AUR); macOS GA.

---

## Phase 6 — After 1.0 (in priority order)

1. Macros/text expansion (F-28) — high user value, no new platform risk.
2. Dictionary container + completion (F-40/F-42) — gated on licence D5.
3. Correction (F-44) and learning (F-41) — gated on measured precision.
4. Emoji/special characters (F-26).
5. Legacy encoding converter (F-61).
6. Prediction (F-43) — only with a local model and a measured win.
7. Plugin ABI + host (F-70/F-71) + method editor (F-72).
8. Clipboard history (F-27) — only with a dedicated threat-model review.

---

## PR sequence (first 20 PRs, exact order)

| # | PR | Deps | Review focus |
|---|---|---|---|
| 1 | Repo hygiene + workspace skeleton + lints | — | structure, licensing |
| 2 | CI matrix + deny/audit | 1 | reproducibility |
| 3 | `drakey-core` types + diffing + tests | 1 | API stability, no unsafe |
| 4 | Validation engine + property tests | 3 | phonotactics correctness |
| 5 | Method loader + schema + tests | 3 | schema expressiveness |
| 6 | Telex rules + 200 cases | 5 | transcript agreement |
| 7 | Simple Telex/VNI/VIQR rules + corpora | 6 | method semantics |
| 8 | Composition state machine + effects | 3, 6 | state machine, safety |
| 9 | Backspace/Escape/repeat + policy recording | 8 | UniKey parity |
| 10 | Session capabilities + degradation | 8 | adapter contract |
| 11 | Fuzz harness | 8 | robustness |
| 12 | Windows DLL skeleton + registration tool | 2 | COM correctness |
| 13 | Windows key sink + edit sessions | 12 | TSF lifecycle |
| 14 | Windows compartments + password + safety | 13 | compatibility |
| 15 | macOS IMK skeleton | 2 | bundle/plist |
| 16 | fcitx5 facade skeleton | 2 | C++ boundary |
| 17 | IBus engine skeleton | 2 | D-Bus surface |
| 18 | Differential oracle harness | 6 | agreement metrics |
| 19 | Phase 1 evidence package | 13–18 | human verification |
| 20 | Config schema v1 + migration | 19 | forward compatibility |

---

## Parallelisation notes for AI agents

- Crates 3–11 are independent of platform adapters and can be built in parallel **after** PR 3.
- The three skeletons (12, 15, 16, 17) are independent of each other but all need PR 2.
- Only one agent should touch `drakey-core` semantics at a time; use a lock file/claim in the issue.
- Never merge a PR that changes engine output without updating `tests/transcripts/`.

## What could compress the roadmap

- Reusing `bamboo-core` as the engine backend (ADR-0005 escape hatch) removes roughly PRs 4–8.
- Dropping macOS from 1.0 removes Phase 4 (but weakens the product promise).
- Dropping IBus (Fcitx-only) removes ~4 PRs but abandons GNOME users.

## What must not be compressed

- Evidence on real devices per platform (F-96). Cross-compilation is not proof.
- The safety checks (surrounding-text verification, fail-open, panic containment).
- Licence verification of any data file.
