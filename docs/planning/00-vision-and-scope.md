# 00 — Vision and scope

**Status:** Draft · **Date:** 2026-12-13 · **Depends on:** none

## 1. One sentence

Drakey is a Vietnamese input method engine that is **correct on the first try, invisible while typing,
and honest about your privacy** — on Windows, Linux and macOS — with an architecture that one small
team can maintain for a decade.

## 2. Why another Vietnamese IME?

The incumbent, UniKey, is a 25-year-old C++ Win32 application: fast, tiny, and beloved. **[F]** It is
also GPL-3.0, structurally tied to a keyboard-hook + `SendInput` design, and has no modern extension
model. The newer generation (OpenKey, ibus-bamboo, fcitx5-lotus, EVKey) improved coverage but largely
inherited the same shape: a monolithic engine fused to one platform's text injection trick.

Nobody in the Vietnamese market has cleanly separated:

- **input method** (what keys mean) from **encoding** (what bytes/characters come out),
- **composition policy** (when text is committed, replaced, or restored) from **OS plumbing**,
- **the engine** from **applications** (candidates, dictionary, settings, plugins).

That separation is the product thesis. It is what makes correctness testable, platforms cheap to add,
and features like prediction or macros possible without rewriting the core.

## 3. Users and jobs

| User | Job to be done | What "good" means |
|---|---|---|
| Vietnamese office worker (Word, Excel, Chrome, Zalo) | Type Vietnamese all day without thinking about the IME | Zero wrong words that need re-typing; no visible underline; never loses a keystroke; works in every app |
| Developer / technical user | Type Vietnamese *and* code/English in the same editor | Clean English passthrough, per-app on/off, predictable Escape/undo behaviour |
| Gaming / chat user | Vietnamese in chat, English/WASD in game | Per-app disable, no swallowed keys |
| Linux user on GNOME or KDE Wayland | Vietnamese input that survives modern desktops | Works through IBus on GNOME, Fcitx 5 on KDE; candidates appear at the caret |
| macOS user | Vietnamese input with macOS conventions | No Accessibility permission, secure fields respected, notarised app |
| Privacy-sensitive user / organisation | Type without surveillance risk | Documented offline-only data flow, no telemetry, auditable source |
| Power user / language nerd | Custom methods, macros, legacy encodings | Data-defined methods, convertible text, no rebuild required |

Non-users for v1: mobile (iOS/Android), browser-only typos, CJK, non-Vietnamese languages, server-side
transliteration.

## 4. Product principles, in priority order

The ordering is deliberate and is used to settle design arguments.

1. **Extensibility and maintainability** — a new method, charset, platform, or UI must be additive.
2. **Correctness** — Vietnamese orthography and IME state must be right, including edge cases.
3. **Latency** — the IME must be invisible; no perceptible delay added to a keystroke.
4. **UX** — no underline by default, sane candidates, per-app control, no surprises.
5. **Startup** — first key after boot/focus must be instant.
6. **Application compatibility** — works in the apps people actually use, including odd ones.
7. **Security and reliability** — never lose text, never crash the host app, never leak input.
8. **RAM and CPU** — small footprint, including the multi-process case on Windows.

Privacy is not in this list because it is not tradeable: it is a constraint that can veto any design.

## 5. Scope

### In scope (product lifetime)

- Vietnamese input methods: Telex, Simple Telex, VNI, VIQR (+ variants), user-defined methods.
- Composition: inline editing, preedit fallback, tone placement (old/new style), case handling,
  backspace reconstruction, restore-original, repeat-to-cancel, English collision handling.
- Candidates / suggestions: completion, prediction, correction (later releases).
- Local dictionaries and local-only learning.
- Macros / shortcuts, per-app profiles, layouts/remapping (later).
- Emoji and special characters (later), clipboard history (later, high risk).
- Dictionary management and conversion tools.
- Plugins / addons with a sandboxed API (post-1.0).
- Legacy Vietnamese encodings, assessed separately (converter first).

### Out of scope (v1, explicitly)

- Mobile platforms.
- Cloud sync of anything, including settings (may be offered later as *user-controlled file export*,
  never automatic).
- Telemetry of any typed content. Crash reporting is opt-in, text-free.
- Non-Vietnamese IME features (CJK conversion, Korean, etc.).
- Legacy 1-byte encodings as *live typing output* on Linux/macOS (technically impossible through
  Unicode-only text paths).
- Being a keyboard layout (we consume existing layouts; we do not replace the physical layout).

## 6. Success metrics

Product-level, measured per release (not vanity metrics):

| Metric | MVP bar | Production bar |
|---|---|---|
| Vietnamese words typed correctly first time on a 500-word corpus | ≥ 99.0 % | ≥ 99.7 % |
| English words accidentally converted (false positives) on an English corpus | ≤ 0.5 % | ≤ 0.1 % |
| Keystrokes lost or duplicated in the app-compatibility matrix | 0 | 0 |
| Host-app crashes attributable to Drakey | 0 | 0 |
| Added key→glyph latency, p99, reference laptop | ≤ 8 ms | ≤ 4 ms |
| Private RAM per host process (Windows), excluding shared dictionary | ≤ 4 MB | ≤ 2 MB |
| Idle CPU | 0 % | 0 % |
| Input data leaving the device | 0 bytes | 0 bytes |

The corpus methodology, the reference hardware, and the current measured numbers live in
[15](15-test-benchmark.md). These bars are **[A]** targets; they are only meaningful once measured.

## 7. What "benchmark UniKey" means here

We do not claim to be faster or better until we have measured the same thing on the same machine.
UniKey is used as:

1. a **behavioural oracle** (recorded input/output transcripts, produced by a human on a Windows lab
   machine, never by copying code),
2. a **performance baseline** (same harness, same hardware, same app),
3. a **UX reference** (what users expect when they press Backspace after `toans`).

UniKey is GPL-3.0; only its *observable behaviour* is studied. **[F]**

## 8. Glossary

| Term | Meaning in this repo |
|---|---|
| **Method** (input method) | Mapping from physical key sequences to Vietnamese letters and tones. Telex, VNI, VIQR. Not an encoding. |
| **Charset / encoding** | Representation of the same text: Unicode NFC/NFD, TCVN3, VISCII, VIQR text, CP1258, NCR. |
| **Composition / token** | The in-progress word the engine owns, plus the raw keys that produced it. |
| **Inline editing** | Committing text directly into the app and editing it with delete+insert (no underline). |
| **Preedit** | Visible composing text owned by the IME (underlined); the app has not received final text. |
| **Effect / op** | A platform-neutral instruction from the engine to the adapter (`insert`, `delete_before`, …). |
| **Adapter / shell** | The thin OS-specific layer (TSF DLL, IMK app, Fcitx addon, IBus service). |
| **Session** | Per input context state: token, last output, capabilities, profile. |
| **Restore** | Putting back the literal keys the user typed (`vieejt` → `vieejt`). |
| **Syllable** | Vietnamese phonological unit: onset + medial + nucleus + coda + tone. |

## 9. Non-goals that people will ask for

- "Sync my settings to my phone" — no automatic sync; a later explicit export/import is possible.
- "Use AI to predict my sentence" — only if it runs fully locally, is opt-in, and is measured; not
  before 1.0.
- "Support my 1990s TCVN3 font in Word" — converter yes, live typing later and only on Windows.
- "Works inside every game" — TSF covers most; games that disable the keyboard are handled correctly
  (keys pass through) rather than forced.
