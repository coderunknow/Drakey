# 04 — Architecture options and comparison

**Status:** Draft · **Date:** 2026-12-13 · **Outcome:** Option B is recommended; see [05](05-architecture.md) and ADR-0001.

Four architectures were considered seriously. They differ mainly in **where the engine lives** and
**how text reaches the application**, which drives latency, crash isolation, compatibility and upkeep.

---

## Option A — One portable app, keyboard hooks everywhere (UniKey/OpenKey shape)

**Shape:** one tray process per OS installs a global low-level keyboard hook (`WH_KEYBOARD_LL` on
Windows, `CGEventTap` on macOS, `libinput`/`evdev` or XRecord on Linux), synthesises keystrokes with
`SendInput`/`CGEventPost`/`uinput`, and keeps its own model of the focused text field.

| Criterion | Assessment |
|---|---|
| Compatibility | Superficially universal; in practice blocked by UIPI/elevated apps, anti-cheat, secure input, Wayland (no global hook), and accessibility permissions |
| Latency | Good (one process, direct injection) but injection adds a round trip |
| Crash isolation | Good (does not run inside host apps) |
| RAM | One process (small) |
| Complexity | Low per OS at first, then explodes: every app's editing behaviour must be reverse-engineered |
| Extensibility | Poor: features are coupled to "fake keystrokes" |
| Privacy/security | Bad: global hook + accessibility permission looks exactly like a keylogger; conflicts with our threat model |
| Platform direction | Actively discouraged: Microsoft blocks IMM32 IMEs; macOS needs Accessibility; Wayland forbids global hooks |

**Verdict:** rejected. It is the incumbent's design and the source of most of its compatibility debt.

---

## Option B — Portable Rust core + native OS IME integration, in-process (recommended)

**Shape:** the engine is a pure Rust library. Each OS gets a *thin* adapter using the sanctioned API:
TSF text service (Windows), InputMethodKit app (macOS), Fcitx 5 addon and IBus engine (Linux). No
global hooks, no synthetic keystrokes in the default path.

| Criterion | Assessment |
|---|---|
| Compatibility | Best available: TSF covers Win32/UWP/Electron via CUAS; IMK covers native and WebKit; IBus/Fcitx cover GNOME/KDE |
| Latency | Excellent: function call, no IPC, no injection |
| Crash isolation | **Worst on Windows** (DLL inside every app) → mitigated by fail-open, panic containment, no I/O on the key path; macOS/Linux isolate naturally |
| RAM | Windows: one copy per app unless dictionaries are shared → **mmap-shared read-only dictionary** (see `10`) |
| Complexity | Medium-high: three platform integrations, each with its own ABI |
| Extensibility | Excellent: core is a library; adapters only translate effects |
| Privacy/security | Best: OS-mediated, no Accessibility, no hooks, no network |
| Install UX | Medium: installer + registration; Windows needs admin, macOS needs notarised pkg |

**Verdict:** recommended. It is the only option that satisfies "native on all three" and "privacy by
construction" at the same time.

---

## Option C — Engine daemon + thin OS clients (IPC on the key path)

**Shape:** one long-lived engine process per user; TSF DLL / IMK app / Fcitx addon forward key events
over shared memory or a Unix socket / named pipe; results come back synchronously.

| Criterion | Assessment |
|---|---|
| Compatibility | Same as B |
| Latency | Adds IPC per keystroke (shared memory can be ~10–50 µs; named pipes/D-Bus more) |
| Crash isolation | Excellent: engine crash does not kill the host app; client can fail-open |
| RAM | Best: one dictionary copy, one cache |
| Complexity | High: protocol, versioning, reconnection, deadlock avoidance, startup ordering, sandbox/AppContainer restrictions |
| Extensibility | Good (one engine to update live) |
| Privacy | Same, plus a new local IPC surface to secure |
| Startup | Requires the daemon to be running before the first key (session agent) |

**Verdict:** rejected for the key path in v1. The Windows in-proc requirement makes IPC a liability
(synchronous IPC inside a UI thread can deadlock the host app; AppContainer apps may not reach the
daemon). It is the right pattern for *optional* services (settings, dictionary compaction, update
check) which are off the key path — and that is how we use it (see [05 §9](05-architecture.md)).

---

## Option D — Build only as framework plugins (Fcitx 5/IBus) + Windows hook

**Shape:** reuse existing Linux framework plugins; on Windows use a hook like everyone else.

| Criterion | Assessment |
|---|---|
| Compatibility | Linux good; Windows poor (hook limits) |
| Latency | Good |
| Complexity | Lowest |
| Extensibility | Medium |
| Direction | Contradicts the brief (native Windows TSF was explicitly requested) and the privacy story |
| Strategic | We would be a fourth GPL-adjacent Linux engine and a fifth Windows hook IME |

**Verdict:** rejected as the product architecture; useful as a *fallback* only if TSF proves
infeasible, which the evidence says it is not (multiple shipping Rust TSF IMEs exist **[F]**).

---

## Option E — Core compiled to WASM, shared by browser and native shells

**Shape:** one engine artifact used by a Chrome extension, a Tauri app and native adapters.

| Criterion | Assessment |
|---|---|
| Compatibility | Browser is irrelevant to a desktop IME; WASM in-process adds overhead and FFI |
| Latency | Extra boundary; wasmi is an interpreter (slower than native) |
| Complexity | Two build targets, two memory models, no benefit |
| Fit | WASM is right for *plugins*, not for the core |

**Verdict:** rejected for the core; retained for the plugin sandbox (ADR-0010).

---

## Scoring summary

Weights follow the product priority order (extensibility/maintainability first; privacy absolute).

| Criterion (weight) | A hook | **B native** | C daemon | D framework-only | E wasm |
|---|---|---|---|---|---|
| Extensibility/maintainability (×5) | 1 | **4** | 4 | 2 | 2 |
| Correctness/compatibility (×4) | 2 | **5** | 5 | 3 | 1 |
| Latency (×3) | 3 | **5** | 3 | 5 | 2 |
| UX (×3) | 2 | **3** | 3 | 2 | 1 |
| Startup (×2) | 4 | **4** | 2 | 4 | 3 |
| RAM/CPU (×2) | 5 | **3** | 5 | 4 | 2 |
| Crash isolation (×1) | 5 | **2** | 5 | 4 | 4 |
| Privacy (veto) | ✗ | **✓** | ✓ | ✓ | ✓ |
| Weighted total | 2.5 | **4.0** | 3.9 | 3.2 | 1.9 |

(Privacy is a veto, not a weighted score: Option A is excluded regardless of its total.)

---

## Why not a hybrid hook fallback in v1?

A hook fallback would cover apps that ignore TSF. But:

- Windows already routes IMM32 apps through CUAS, so the gap is narrower than it looks. **[F]**
- Hooks require signing + reputation, trip anti-cheat, fail against elevated apps, and cannot see the
  text field — exactly the bugs we are trying to escape.
- Every hook adds a permanent privacy and security liability to the product's threat model.

**Decision:** no hook in v1. Revisit only with measured evidence of a large app class that TSF cannot
serve, and only as an explicitly opt-in, per-app "compatibility mode" (see [18](18-risk-register.md) R7).

---

## Non-obvious consequences of Option B

1. **The Windows DLL must be boring.** No allocation storms, no logging, no file I/O, no locks on the
   key path. Everything expensive is lazy and off-thread.
2. **Shared immutable data is mandatory**, not an optimisation: 15 apps × 20 MB dictionary = 300 MB
   otherwise. mmap gives OS page-cache sharing across processes. **[A]**
3. **The adapters must be interchangeable.** The engine emits platform-neutral effects, so adding a
   fourth frontend (e.g. a text-editor plugin) costs adapter code only.
4. **Settings cannot live in the adapter.** One config format, one migration path, read by every
   process ([05 §10](05-architecture.md)).
