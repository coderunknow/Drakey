# 05 — Architecture decision (recommended)

**Status:** Draft · **Date:** 2026-12-13 · **Supersedes:** [04](04-architecture-options.md) evaluation
**Audience:** implementers, reviewers, future maintainers

---

## 1. The shape in one diagram

```
                       ┌──────────────────────────────────────────────┐
                       │                 drakey-core                  │
                       │  keys → token state → syllable → effects      │
                       │  pure, deterministic, no I/O, no unsafe       │
                       └───────▲───────────────▲──────────────▲───────┘
                               │               │              │
             ┌─────────────────┴──┐   ┌────────┴───────┐  ┌───┴─────────────┐
             │ drakey-methods     │   │ drakey-charset │  │ drakey-dict     │
             │ Telex/STelex/VNI/  │   │ Unicode,legacy │  │ mmap + journal  │
             │ VIQR/custom (data) │   │ transforms     │  │ (feature-gated) │
             └─────────▲──────────┘   └────────▲───────┘  └───▲─────────────┘
                       │                       │              │
                 ┌─────┴───────────────────────┴──────────────┴─────┐
                 │                 drakey-session                   │
                 │ per-context state, capabilities, effect planner, │
                 │ config snapshot, error containment, metrics      │
                 └───────▲──────────────▲───────────────▲───────────┘
                         │              │               │
             ┌───────────┴──┐  ┌────────┴──────┐  ┌─────┴──────────┐
             │ drakey-ffi   │  │ drakey-ibus   │  │ drakey-settings│
             │ C ABI v1     │  │ (bin, D-Bus)  │  │ (UI + tray)    │
             └───▲──────▲───┘  └───────────────┘  └────────────────┘
                 │      │
     ┌───────────┴──┐ ┌─┴─────────────┐ ┌──────────────────────┐
     │ Windows TSF  │ │ fcitx5 facade │ │ macOS IMK (Swift)    │
     │ cdylib (Rust)│ │ (C++ .so)     │ │ staticlib (Rust)     │
     └──────────────┘ └───────────────┘ └──────────────────────┘
```

**Rule of the diagram:** arrows point *down* only. No lower layer knows about an upper layer. No
adapter contains orthography, encoding, or composition policy.

---

## 2. Process model (per OS)

| OS | What runs | Lifetime | Consequences |
|---|---|---|---|
| Windows | `drakey_tsf.dll` (x86/x64/ARM64) loaded into **every** process that uses text | until host exits | Must be tiny, panic-free, no I/O/locks on key path; shared immutable dictionary via mmap |
| Settings CLI (interim) | `drakey-settings` | user session | Validates and edits configuration offline; no GUI or tray |
| macOS | `Drakey.app` (IMK server), one process per user | login session | Can hold dictionary in RAM; crash affects Drakey only |
| Linux | fcitx5 addon inside `fcitx5` process; IBus engine as its own process | session | Same as macOS; fcitx5 crash affects all input until restart |
| All | No background service on the key path; no network | — | Privacy + latency |

**No daemon on the key path** (ADR-0001). The settings app may write files that adapters read; adapters
never call the settings app synchronously.

---

## 3. Workspace layout

```
drakey/
├─ Cargo.toml                     # workspace, resolver = "2", edition 2021, MSRV 1.75
├─ crates/
│  ├─ drakey-core/                # ✅ implemented: letter/tone/syllable model, methods, engine
│  ├─ drakey-methods/             # ✅ implemented: TOML reader + method file loader
│  ├─ drakey-charset/             # planned: internal model <-> output encodings
│  ├─ drakey-dict/                # planned: mmap dictionary format, journal (feature-gated)
│  ├─ drakey-suggest/             # planned: completion/prediction/correction
│  ├─ drakey-config/              # planned: schema, defaults, migration
│  ├─ drakey-session/             # ✅ implemented: capabilities, secure fields, inline/preedit
│  ├─ drakey-ffi/                 # ✅ implemented: C ABI v1 (cdylib + rlib)
│  ├─ drakey-cli/                 # ✅ implemented: type/check/bench/validate/method
│  └─ drakey-plugin-{api,host}/   # later (WASM)
├─ adapters/
│  ├─ drakey-windows-tsf/         # cdylib, COM, Rust
│  ├─ drakey-linux-fcitx5/        # cdylib (Rust) + cpp/ facade + CMake
│  └─ drakey-linux-ibus/          # binary, zbus
├─ platform/macos/                # Xcode/Swift package for Drakey.app
├─ apps/settings/                 # dependency-free CLI config editor
├─ data/                          # planned: method/charset files (methods are code-shaped today)
├─ tests/                         # planned: shared corpora, transcripts, oracle recordings.
│                                 # Today: crates/drakey-core/tests/{data,common,*.rs}
├─ docs/ (this directory + user + dev)
└─ .github/workflows/
```

\* `drakey-core` should compile for `no_std` targets if it costs nothing (it makes portability and
determinism obvious), but this is not a hard requirement; `alloc` is allowed with a fixed-capacity
fast path for the token buffer.

**Implementation status:** the portable workspace now also includes configuration, method loading and session crates, plus the separate settings application. No platform adapter exists. The current crate inventory, test counts and deviations are maintained in [22-implementation-status.md](22-implementation-status.md).

**Language budget:** Rust everywhere except (a) the fcitx5 facade (~300–600 lines C++), (b) the macOS
app shell (Swift/ObjC, IMK is Objective-C), (c) packaging scripts. No C++/Swift business logic.

---

## 4. Module responsibilities and dependency rules

| Crate | Owns | Must not |
|---|---|---|
| `drakey-core` | `KeyEvent`, `Effect`, token state machine, syllable model, tone placement, validation, diffing | do I/O, read config files, know about OS APIs, allocate unboundedly, use `unsafe` |
| `drakey-methods` | method definitions (data), rule interpreter, method registry | know about encodings or UI |
| `drakey-charset` | internal grapheme model → Unicode/legacy bytes and back, NFC/NFD normalisation | know about composition |
| `drakey-dict` | dictionary container format, mmap load, lookup, learning journal, compaction | be required for basic typing (feature-gated) |
| `drakey-suggest` | ranking, completion, prediction, correction scoring | write to disk directly |
| `drakey-config` | schema vN, defaults, validation, migration, profiles | perform I/O beyond a passed-in reader/writer |
| `drakey-session` | capability negotiation, effect planning, config snapshot, panic containment, metrics | contain orthography rules (delegate to core) |
| `drakey-ffi` | stable C ABI, handle lifetimes, string marshalling, error codes | contain logic |
| adapters | OS event plumbing, text insertion, candidate UI, registration | contain rules, config parsing, or encoding tables |
| `drakey-settings` | CLI config edits, preview, diagnostics and bounded file writes | sit on the key path |

**Enforced by CI [A]:**
1. `cargo tree -p drakey-core` must contain only `unicode-normalization`-class dependencies (allowlist
   in `deny.toml`), no `windows`, no `objc2`, no `zbus`.
2. `drakey-ffi` is the only crate allowed to use `extern "C"` exports.
3. `unsafe` is denied by lint in every crate except `drakey-ffi` (marshalling) and adapters
   (COM/ObjC/D-Bus glue), each with `// SAFETY:` comments and a review checklist.
4. Adapters are excluded from coverage of engine logic; engine crates must keep ≥ 90 % line coverage
   of decision logic.

---

## 5. Data contracts (versioned, platform-neutral)

These types live in `drakey-core` and are mirrored in the C ABI. They are the *only* things adapters
see. Full semantics: [07-spec-engine.md](07-spec-engine.md).

```rust
pub struct KeyEvent {
    pub seq: u64,              // monotonically increasing per session
    pub code: KeyCode,         // physical/logical key, adapter-mapped
    pub ch: Option<char>,      // produced character if any (layout-resolved)
    pub mods: Modifiers,       // ctrl, alt, shift, meta, caps
    pub repeat: bool,
    pub kind: KeyKind,         // Down | Up | Other (focus, tap)
}

pub struct Modifiers { pub ctrl: bool, pub alt: bool, pub shift: bool,
                       pub meta: bool, pub caps: bool }

pub enum KeyCode { Char(char), Backspace, Enter, Tab, Escape, Space,
                   Left, Right, Up, Down, Home, End, Delete,
                   PageUp, PageDown, Other(u32) }

pub enum Effect {
    PassThrough,                                   // key goes to the app unchanged
    Insert { text: SmolStr },                      // insert at caret
    ReplaceBefore { delete: DeleteSpec, text: SmolStr }, // delete then insert
    Preedit { text: SmolStr, caret: Option<u32>, visible: bool },
    CommitPreedit { text: SmolStr },
    ClearPreedit,
    Restore { text: SmolStr },                     // put raw keys back
    CandidateWindow { items: SmallVec<[Candidate; 9]>, selected: u8, visible: bool },
    Status { language: Lang, method: MethodId },    // language-bar / tray state
}

pub enum DeleteSpec { Graphemes(u16), CodePoints(u16), Utf16(u16), Bytes(u16) }
```

**Implemented subset (2026-12-14, open gap).** `drakey-session` emits three effects, not the
nine above: `Replace { before: usize, text }` (the `Insert` and `ReplaceBefore` roles, with the count in
code points), `Preedit { text }` (no `caret` or `visible` fields), and `CommitPreedit { text }`. A closed
preedit is cleared with `Preedit { text: "" }`; `ClearPreedit` is not implemented. `Restore`,
`CandidateWindow`, `Status`, and `DeleteSpec` are not implemented; they belong to the adapter tasks
(T-111, T-204, T-209). Each session call returns at most one effect (see
[22 §5](22-implementation-status.md)).

Rules:

1. **Effects are declarative and bounded.** `ReplaceBefore` can never delete more than
   `MAX_REPLACE_UNITS` (default 32 graphemes) — a hard safety limit against runaway deletion.
2. **The engine never sees the raw document** unless the adapter supplies `SurroundingText`; when it
   does, it is used read-only for safety checks and immediately dropped.
3. **Same input ⇒ same effect stream** for a given `(config, method, capabilities, key sequence)`.
   No clocks, randomness, or filesystem in `drakey-core`.
4. **Capabilities modify plans, not rules.** With `delete_before = false`, `ReplaceBefore` degrades to
   `Preedit`; with `surrounding_text = false`, inline editing is only allowed while the engine still
   owns the token (it knows what it wrote).

---

## 6. Composition algorithm (summary; full spec in 07)

State per input context:

```rust
struct Token {
    raw: SmallVec<[char; 32]>,       // exactly what the user typed (no modifiers)
    output: SmolStr,                 // what we last committed/displayed
    committed: bool,                 // output is in the app, not in preedit
    method: MethodId,
    start_seq: u64,
}
```

On each key:

1. **Filter:** modifiers (Ctrl/Alt/Meta), navigation, function keys → `PassThrough`, and if a token is
   active, *commit it first* (never strand composing text).
2. **Boundary:** Space, punctuation, Enter, Tab, arrows, click/focus loss → commit token, reset.
3. **Backspace with active token:** pop last raw key, recompute output, diff, emit minimal
   `ReplaceBefore`. If the token becomes empty, commit the remaining text and pass the key through.
4. **Escape:** `Restore { text: raw }`, reset (documented as "restore original"), unless the user
   configured Escape to pass through.
5. **Normal key:** append to `raw`, run the method, validate the syllable, produce `output'`.
   - If the method consumes the key (tone/shape modifier applied) → diff `output` → `output'`.
   - If the key is not part of a Vietnamese sequence → mark token "not Vietnamese", keep literal text,
     and stop consuming (English passthrough).
6. **Repeat-to-cancel:** same tone key pressed twice on the same token undoes the tone and emits the
   literal key (UniKey-compatible; verified by transcript tests, `[?]` pending).
7. **Diffing:** compute the longest common prefix in **graphemes**, delete the differing suffix using
   the adapter's `DeleteSpec`, insert the new suffix. Never delete more than we previously wrote.

**Safety invariant (non-negotiable):** if the adapter reports a surrounding-text mismatch with what we
believe we wrote, the engine **abandons inline editing** for that token (no deletions) and falls back to
preedit or pass-through. Losing a word is bad; deleting a user's paragraph is unacceptable.

---

## 7. OS/FFI boundaries

### 7.1 C ABI v1 (`drakey-ffi`)

Purpose: let platform adapters call the engine and host-policy session without exposing Rust types. The public, declaration-only header is `crates/drakey-ffi/include/drakey.h`; `tests/c_header_smoke.c` compiles every exported symbol against it in CI.

```c
/* C ABI v1 — crates/drakey-ffi/include/drakey.h. */
typedef struct DrakeyEngine DrakeyEngine;   /* opaque, thread-affine */

uint32_t drakey_abi_version(void);                      /* == 1 */
DrakeyEngine *drakey_engine_new(uint32_t method, uint32_t tone_style);
void drakey_engine_free(DrakeyEngine *engine);

int32_t drakey_engine_key(DrakeyEngine *engine, uint32_t codepoint);
int32_t drakey_engine_backspace(DrakeyEngine *engine);
int32_t drakey_engine_escape(DrakeyEngine *engine);
void    drakey_engine_reset(DrakeyEngine *engine);

uint32_t    drakey_engine_before(const DrakeyEngine *engine);
const char *drakey_engine_text(const DrakeyEngine *engine);  /* UTF-8, NUL-terminated */
```

`drakey_engine_key` and friends return `DRAKEY_PASS_THROUGH` (host handles the key) or
`DRAKEY_REPLACE` (host deletes `drakey_engine_before` code points and inserts `drakey_engine_text`).

Rules as implemented:

- **No unwinding across FFI.** Entry points contain panics and return pass-through/error status; the key path is fail-open.
- **No ownership transfer.** Returned text is UTF-8 and owned by the handle; adapters copy it before the next mutating call.
- **Threading:** engine and session handles are thread-affine (create, use and free on one thread). The adapter owns one session per focused field/context.
- **Null tolerance:** entry points tolerate null handles and fail open; string arguments must be null or valid NUL-terminated UTF-8.
- **Versioning:** `drakey_abi_version()` is checked at load time and currently returns 1. Engine and session effects, security flags and capabilities are implemented in v1. They are documented in the public header; C compilation of the header is part of the Ubuntu CI checks. No Windows TSF adapter consumes this ABI yet.

### 7.2 Windows boundary

- `cdylib` exporting `DllGetClassObject`, `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer`.
- COM interfaces implemented with the `windows` crate (`#[implement]`) — no hand-written vtables.
- `DllMain` only calls `DisableThreadLibraryCalls`. All other work happens on `Activate`.
- All COM objects are apartment-threaded; no cross-thread COM calls from the engine.
- **Every** COM method validates pointers, never returns `E_FAIL` without logging locally (text-free),
  and never blocks longer than ~1 ms.

### 7.3 macOS boundary

- `staticlib` (`drakey_imk`) + a Swift/ObjC target that owns `IMKServer`, `IMKInputController`, the
  candidate panel and `Info.plist`.
- Swift calls only the C ABI (module map), never Rust internals.
- No JIT, no unsigned executable memory, no `com.apple.security.cs.disable-library-validation` unless
  absolutely required for a plugin host (it is not, for WASM).

### 7.4 Linux boundaries

- **Fcitx 5:** C++ facade only; it converts `fcitx::KeyEvent` → `DrakeyKey`, applies returned effects
  through `InputContext` (`commitString`, `deleteSurroundingText`, `inputPanel().setPreedit`,
  `updateUserInterface`), and owns the `InputContextProperty`. No rules in C++.
- **IBus:** pure Rust binary; D-Bus objects via `zbus`; uses `update_preedit_text`, `commit_text`,
  `delete_surrounding_text`, `forward_key_event`, `update_lookup_table`.

### 7.5 unsafe inventory (target)

| Location | Why unsafe | Controls |
|---|---|---|
| `drakey-ffi` | raw pointers, buffer writes | `catch_unwind`, null checks, `SAFETY:` comments, miri on host tests |
| Windows adapter | COM vtables, Win32 calls | `windows` crate wrappers, no manual vtables |
| macOS shell | Objective-C bridging | Swift/ObjC only; C ABI checked |
| fcitx5 facade | C++ ABI + `dlopen` semantics | compile-time version check, runtime capability probe |
| `drakey-dict` | mmap of read-only file | validated header, bounds-checked accessors, `MADV_*` avoided |

`unsafe` per crate is reported in CI (`cargo geiger` or a grep gate) and must trend down.

---

## 8. Threading and event model

| Concern | Decision |
|---|---|
| Key handling | Synchronous on the platform's input thread; **budget ≤ 1 ms** for the session call |
| Config reload | Snapshot `Arc<Config>` swapped atomically (`arc-swap`), checked on focus change, not per key |
| Dictionary load | Lazy, on first lookup, off the key path if possible; mmap is O(1) |
| Learning writes | Buffered in memory; flushed by a background thread (macOS/Linux/fcitx5) or by the settings app (Windows), never on the key path |
| Metrics | In-memory counters only; no timers; exported to settings on request |
| Timers | **None** in adapters. No polling loops. Idle CPU must be 0 % |
| Shutdown | Flush journal, drop sessions, never block host exit (best-effort with timeout) |

**Windows-specific:** the DLL may be loaded into processes with arbitrary thread counts; all shared
state is `OnceLock`/`Arc` + atomics. No `thread_local!` that outlives the session and no global
destructors that allocate.

---

## 9. Error handling and recovery

Error taxonomy (returned by the C ABI and mapped per adapter):

| Code | Meaning | Adapter behaviour |
|---|---|---|
| `DRAKEY_OK` | success | apply effects |
| `DRAKEY_PASS` | engine declined the key | pass through |
| `DRAKEY_ERR_PANIC` | contained Rust panic | pass through, disable engine for this process/session, record counter |
| `DRAKEY_ERR_BUFFER_TOO_SMALL` | output buffer | retry once with required size, else pass through |
| `DRAKEY_ERR_CONFIG` | bad config | use built-in defaults, notify settings app |
| `DRAKEY_ERR_STATE` | inconsistent session (app text changed under us) | drop token, no deletions, pass through |
| `DRAKEY_ERR_UNSUPPORTED` | capability missing | degrade (preedit → insert) |

Recovery rules:

1. **Fail open.** A broken IME must never block typing. On any internal error, the key goes to the app.
2. **Never destructive on doubt.** No deletions when the surrounding text does not match our model.
3. **Crash-loop breaker.** After 3 panics in one process (Windows) or one session (others), disable the
   engine until the next app/session restart.
4. **Local diagnostics only.** Error counters and a text-free ring buffer; opt-in export by the user.
5. **Host protection:** `catch_unwind` + `panic = "abort"` is **not** used for the cdylib (abort would
   kill the host); workspace release profile uses `panic = "unwind"` for adapter crates.

---

## 10. Configuration, storage and migration

Single schema, three OS locations, one migration implementation:

| Data | Windows | macOS | Linux |
|---|---|---|---|
| Config | `%APPDATA%\Drakey\config.toml` | `~/Library/Application Support/Drakey/config.toml` | `$XDG_CONFIG_HOME/drakey/config.toml` |
| Profiles/per-app rules | same file (`[[profiles]]`) | same | same |
| Learning journal | `%LOCALAPPDATA%\Drakey\learning.log` | `.../Drakey/learning.log` | `$XDG_DATA_HOME/drakey/learning.log` |
| Dictionary artifact | `%ProgramFiles%\Drakey\data\vi.dict` (read-only, app-container safe) | `Drakey.app/Contents/Resources/vi.dict` | `/usr/share/drakey/vi.dict` |
| Logs | `%LOCALAPPDATA%\Drakey\logs\` | `~/Library/Logs/Drakey/` | `$XDG_STATE_HOME/drakey/logs/` |

Rules:

- **Schema version in the file**; unknown *newer* version ⇒ read-only defaults + warning (never
  downgrade silently).
- **Atomic writes:** temp file + `rename`; keep `config.toml.bak` (one generation).
- **Migration chain** `v1→v2→…`, each step pure and unit-tested against fixtures.
- **Corrupt config** ⇒ defaults + `.broken` copy, never crash.
- **No secrets** in config. No machine identifiers. No absolute paths imported from other machines.
- **Read-only filesystem tolerance** (AppContainer, sandboxed hosts): engine runs on defaults.

Schema draft (final in [drakey-config](07-spec-engine.md) §9 / Phase 1):

```toml
schema_version = 1

[engine]
method = "telex"            # telex | simple_telex | vni | viqr | custom id
tone_style = "old"          # old (hòa) | new (hoà)
spell_check = true          # only convert plausible Vietnamese
auto_restore = true         # English collision recovery
inline_edit = "auto"        # auto | always | never (preedit)
escape = "restore"          # restore | passthrough

[hotkeys]
toggle = "ctrl+shift"
restore_word = "ctrl+shift+z"

[[profiles]]                 # per application
match = "code.exe"
method = "simple_telex"
enabled = false
```

---

## 11. Plugin boundary (post-1.0, designed now)

- Plugins are **WASM modules** executed by `wasmi` (interpreter, no JIT — required for macOS hardened
  runtime without `allow-jit`).
- Plugin gets: current token (raw keys), method id, config subset it declared, capability grants.
- Plugin returns: at most one effect **or** a transformed token; the host validates and bounds it.
- No filesystem, no network, no clock, no threads; fuel metering per call (≤ 1 ms budget).
- Versioned ABI (`drakey_plugin_abi = 1`), manifest with declared permissions, disabled on mismatch.
- Full spec: [11-spec-plugin-abi.md](11-spec-plugin-abi.md).

---

## 12. Security boundaries (summary; details in 16)

| Boundary | Trust | Control |
|---|---|---|
| Host app ↔ TSF DLL | host is untrusted input | validate all pointers/strings; no assumptions about text store |
| Adapter ↔ engine | trusted, same process | C ABI, length-prefixed, `catch_unwind` |
| Engine ↔ filesystem | untrusted files | schema validation, bounds checks, CRC, read-only mmap |
| Settings app ↔ config | untrusted user input | validation, no code execution, atomic writes |
| Plugin ↔ engine | **untrusted code** | WASM sandbox, capabilities, fuel, no I/O |
| Update channel ↔ binaries | untrusted network | signed manifests, TLS, rollback protection |
| Telemetry | does not exist | no network code in engine crates (CI check) |

---

## 13. Build and target matrix

| Target | Toolchain | Artifact | Built in CI |
|---|---|---|---|
| `x86_64-pc-windows-msvc` | stable + MSVC | `drakey_tsf.dll`, settings exe | yes (windows-latest) |
| `i686-pc-windows-msvc` | stable + MSVC | 32-bit TSF DLL | yes |
| `aarch64-pc-windows-msvc` | stable + MSVC | ARM64 TSF DLL | yes (windows-11-arm) |
| `x86_64-unknown-linux-gnu` | stable | fcitx5 `.so`, ibus bin, settings | yes (ubuntu 22.04/24.04/26.04) |
| `aarch64-unknown-linux-gnu` | stable | same (cross) | yes (ubuntu-*-arm) |
| `aarch64-apple-darwin` | stable + Xcode | staticlib, settings | yes (macos-latest) |
| `x86_64-apple-darwin` | stable + Xcode | staticlib (universal) | yes (macos-15-intel) |

Reproducibility: pinned toolchain, `Cargo.lock` committed, `--locked`, `SOURCE_DATE_EPOCH` honoured in
packaging, `-Zremap-path-prefix` equivalent for release builds (via `RUSTFLAGS`).

---

## 14. What would make us revisit this architecture

Recorded so the decision is falsifiable:

1. Windows TSF cannot serve a **large** app class we care about, and hooks measurably can (R7).
2. In-proc dictionary sharing fails in practice (RSS blows up) ⇒ move dictionary to a broker process.
3. Fcitx 5 ABI churn makes the facade a maintenance tax ⇒ reduce to IBus-only on Linux.
4. macOS hardened runtime blocks the staticlib approach ⇒ switch to an XPC service.
5. Vietnamese orthography rules prove too dynamic for data files ⇒ move rules into code (unlikely).
