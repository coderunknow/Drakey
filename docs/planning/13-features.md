# 13 — Full prioritised feature list

**Status:** Draft · **Date:** 2026-12-13
**Legend:** Size S/M/L/XL (rough effort *for an AI agent with human review*, not calendar time) ·
Priority P0 (MVP blocker), P1 (1.0), P2 (post-1.0), P3 (research/optional)
**Rule:** a feature without acceptance criteria is not a feature — every P0/P1 row maps to criteria in
[20](20-criteria.md) and to a task in [14](14-roadmap.md).

---

## A. Engine and typing (the product)

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-01 | Telex method | **P0** | M | Conformance corpus ≥ 200 cases; repeat-to-cancel; `[`/`]`; `z` removes tone |
| F-02 | Simple Telex method | **P0** | S | Leading `w` literal; `[`/`]` literal (UniKey 4.6 RC2 semantics) |
| F-03 | VNI method | **P0** | M | Digits as modifiers only in valid contexts; digits otherwise literal |
| F-04 | VIQR method (+ VIQR\*) | **P0** | M | Escape `\`; `(` breve, `+`/`*` horn |
| F-05 | Tone placement, old and new style | **P0** | M | `hòa/hoà`, `khỏe/khoẻ`, `thủy/thuỷ` only; `gi`/`qu` onsets |
| F-06 | Case handling (lower/title/upper, mixed) | **P0** | M | `DD`→`Đ`, `TOANS`→`TOÁN`, mixed never invents case |
| F-07 | Structure-based syllable validation | **P0** | L | Drives spell-check and English passthrough |
| F-08 | Inline editing with diff-based replacement | **P0** | L | No underline; safety abort on mismatch |
| F-09 | Preedit fallback mode | **P0** | M | When deletion/verification unavailable |
| F-10 | Backspace semantics with token | **P0** | M | Matches recorded UniKey transcript (policy pinned in Phase 1) |
| F-11 | Escape → restore raw keys | **P0** | S | `vieejt` → `vieejt` |
| F-12 | Repeat-to-cancel | **P0** | S | `ass`→`as`, `aww`→`aw`, `ddd`→`dd` |
| F-13 | Restore last word hotkey | **P1** | S | Refuses without verifiable text. **Session and C ABI done** (`restore_last_word`); the hotkey and the platform adapters are pending |
| F-14 | English collision recovery / auto-restore | **P1** | L | ≤ 0.1 % false positives on English corpus |
| F-15 | Custom method files (load/validate) | **P1** | M | Invalid files rejected with reasons; top-level and profile method IDs resolve uniquely across configured directories |
| F-16 | UTF-8/NFC + NFD output; VIQR/NCR escapes | **P1** | M | Round-trip property tests |
| F-17 | Typing statistics (local, text-free) | **P3** | S | Opt-in, counters only |

## B. Composition, UX and per-app behaviour

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-20 | Per-app enable/disable (rules by executable/bundle id) | **P0** | M | UniKey 4.6 RC1 parity; no app-name hacks in core |
| F-21 | Per-app method/profile override | P1 | M | Profiles can choose custom method IDs; per-app overrides remain built-in-only pending adapter dispatch |
| F-22 | Secure/password field suppression | **P0** | S | No composition, no learning, no candidates |
| F-23 | Focus/click/arrow boundary handling | **P0** | M | Never strand composing text |
| F-24 | Toggle Vietnamese/English (hotkey + language bar) | **P0** | M | State visible in tray/language bar |
| F-25 | Candidate window (basic) | P1 | L | Only for correction/macros; inline-safe |
| F-26 | Emoji / special-character picker | P2 | M | Local, searchable, no network |
| F-27 | Clipboard history | P3 | L | Opt-in, local, never synced; high privacy risk |
| F-28 | Text expansion / macros | P1 | M | TSV/TOML list; conflict rules with methods. **Engine, session and CLI done** (`data/macros/`, `drakey macros check`, `drakey type --macros`); the C ABI and `config.toml` are pending (the latter is an ADR-0012 owner decision) |
| F-29 | Per-app "game mode" heuristic | P2 | M | Uses platform signals (compartments), not process names only |
| F-30 | Smart switch English/Vietnamese | P2 | L | Requires precision; must be off by default |
| F-31 | Undo/redo integration for IME edits | P2 | M | Platform-specific, best-effort |

## C. Dictionaries, learning, prediction

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-40 | Base dictionary container + lookup | P1 (behind flag) | L | Blocked by data licence D5 |
| F-41 | Local learning journal | P2 | M | IDs only by default; bounded; compacted |
| F-42 | Completion (prefix) | P2 | M | Only after F-40 |
| F-43 | Prediction (next word) | P2 | L | Local n-gram; must beat no-suggestion baseline |
| F-44 | Correction (typo/telex-order) | P2 | L | Precision-first; never silently replace |
| F-45 | Personal dictionary management UI | P2 | M | Import/export; delete-all proof |
| F-46 | Dictionary packs (user-initiated import) | P2 | S | No auto-download |
| F-47 | Context-aware ranking | P3 | L | Research; privacy-preserving; local only |

## D. Platforms and integration

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-50 | Windows TSF text service (x64) | **P0** | XL | Works in Notepad, Word, Chrome, Edge, VS Code, Terminal, Settings |
| F-51 | Windows 32-bit DLL + registration | **P0** | M | 32-bit app test; same CLSID |
| F-52 | Windows ARM64 build | P1 | M | Snapdragon device test |
| F-53 | Windows installer (per-user + machine-wide) | **P0** | L | Sign, register, uninstall cleanly |
| F-54 | Windows portable ZIP | P1 | S | No admin if possible; documented limits |
| F-55 | Linux fcitx5 addon | P1 | L | Facade + core; KDE Wayland test |
| F-56 | Linux IBus engine | P1 | L | GNOME Wayland test |
| F-57 | Linux packages (deb/rpm/AUR) | P1 | M | Native only; no Flatpak/AppImage |
| F-58 | macOS IMK app | P1 | XL | Telex typing in TextEdit, Safari, Xcode, Slack |
| F-59 | macOS packaging/sign/notarise | P1 | L | Gatekeeper clean install |
| F-60 | Update checker (user-initiated) | P2 | M | No auto-download of anything; signed manifest |
| F-61 | Legacy encoding converter (file) | P2 | L | TCVN3/VNI/VISCII/VPS |
| F-62 | Clipboard converter | P3 | M | Explicit user action |
| F-63 | Browser-based demo/playground | P3 | M | WASM core; useful for testing, no user text |

## E. Extensibility and platform infrastructure

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-70 | Plugin ABI + WASM host | P3 | XL | After 1.0; spec in 11 |
| F-71 | Plugin permission UI | P3 | M | Plain-language grants |
| F-72 | Method editor UI | P3 | M | Edits TOML safely |
| F-73 | CLI replay/diff/bench tooling | **P0** (dev) | M | Required for golden tests |
| F-74 | Golden transcript test harness | **P0** (dev) | M | CI gate |
| F-75 | Fuzz harness | **P0** (dev) | M | No panics, bounded output |
| F-76 | Benchmark harness + baseline recorder | **P0** (dev) | M | Includes UniKey baseline procedure |
| F-77 | Diagnostics bundle (text-free) | P1 | S | User-triggered, redacted, local file |

## F. Settings and preferences

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-80 | Native settings shell (keyboard-accessible, audited dependencies; tray optional) | **P0** | L | Deferred until an approved UI/dependency strategy and Windows adapter exist |
| F-81 | Method/tone-style/spell-check settings | **P0** | M | Apply without restart |
| F-82 | Per-app rules editor | P1 | M | Add by picking running app |
| F-83 | Import/export settings | P1 | S | File only; no sync |
| F-84 | Reset to defaults / repair | P1 | S | Also fixes broken registration |
| F-85 | Accessibility (keyboard nav, screen reader) | P1 | M | Settings + candidate window |

## G. Quality, security, release engineering

| ID | Feature | Priority | Size | Notes / acceptance |
|---|---|---|---|---|
| F-90 | CI matrix (3 OS, 3 Windows arches) | **P0** (dev) | M | Public runners, free |
| F-91 | `cargo-deny` licence/advisory gate | **P0** (dev) | S | Allowlist in 06 |
| F-92 | Reproducible release builds | P1 | M | Documented, verified |
| F-93 | Crash reporting (opt-in, text-free) | P3 | M | Default off |
| F-94 | Security policy + disclosure process | P1 | S | `SECURITY.md` |
| F-95 | Threat model maintenance | P1 | S | Reviewed each release |
| F-96 | Native compatibility matrix runs | **P0** (manual) | L | Human on device; recorded evidence |

---

## MVP cut line (what ships in the first public release)

**In:** F-01…F-08, F-10…F-12, F-20, F-22…F-24, F-50, F-51, F-53, F-73…F-76, F-80, F-81, F-90, F-91,
F-96, plus Windows x64/x86 only.

**Out of MVP (deliberately):** all candidates/prediction/learning (F-25, F-40…F-47), macros (F-28),
macOS and Linux shipping builds (their skeletons are built in Phase 1 but productised later), legacy
encodings (F-61), plugins (F-70), clipboard history (F-27).

**Definition of "focused":** the first release must make a Windows user stop using UniKey for a week
without missing a feature. That is the only bar.

---

## Feature dependency graph (critical edges)

```
F-07 validation ──► F-14 auto-restore ──► F-30 smart switch
F-08 inline ──► F-25 candidates ──► F-40 dictionary ──► F-42/43/44
F-73/74/75 harness ──► every engine feature (no feature without tests)
F-50 TSF ──► F-51 32-bit ──► F-53 installer ──► F-80 settings
F-70 plugins ──► F-71 permissions ──► F-72 method editor
D5 licence ──► F-40 ──► F-41 ──► F-42/43
```

---

## Explicitly rejected features (so they stop being proposed)

| Feature | Why rejected |
|---|---|
| Cloud sync of settings/dictionaries | Privacy; no server; export/import covers the need |
| Online prediction / LLM continuation | Sends text off-device; latency; cost |
| Telemetry "to improve accuracy" | Absolute privacy rule |
| Native plugin DLLs | Unsandboxed code in every host app |
| Auto-update without user consent | Supply-chain and trust; user-initiated update checks only |
| Keyboard-layout replacement | Out of scope; we consume layouts |
| Live TCVN3 typing in v1 | Requires injection; breaks modern text APIs (ADR-0009) |
| Mobile ports before 1.0 | Dilutes focus; different UX entirely |
