# 02 — Market and competitor research

**Status:** Draft · **Date:** 2026-12-13 · **Method:** primary repos/releases, vendor pages, platform docs
**Caution:** star counts and dates are snapshots taken on 2026-12-13. Closed-source products are
described only by observable behaviour and public claims.

## 1. What the Vietnamese IME market actually looks like

Four product shapes coexist:

1. **Windows hook-based IMEs** (UniKey, EVKey): a global `WH_KEYBOARD_LL` hook plus `SendInput`, with
   a tray app. No OS integration, works almost everywhere, fights anti-cheat and elevated windows.
2. **Framework engines on Linux** (ibus-bamboo, fcitx5-lotus, fcitx5-unikey): a plugin inside IBus or
   Fcitx 5. Correct integration model, but tied to one desktop stack at a time.
3. **macOS InputMethodKit apps** (OpenKey, built-in Vietnamese, GoTiengViet): the sanctioned path.
4. **Platform built-ins**: Windows ships Vietnamese input; macOS ships Telex / Simple Telex / VIQR
   input sources. These are the real default competitor — free, pre-installed, "good enough".

The gap is not "another Telex engine". It is a **maintained, cross-platform, privacy-clean engine with
modern composition control and an extension model**, which none of the above has.

## 2. Competitor matrix

| Product | Platforms | Stack | Licence | Integration | Notable strengths | Notable gaps / risks |
|---|---|---|---|---|---|---|
| **UniKey** 4.6 RC2 (2023), 4.6 RC2 ARM64 (2025) | Windows | C++ / Win32 | **GPL-3.0** | `WH_KEYBOARD_LL` hook + injection | Speed, size, ubiquity, macros, per-app on/off (4.6 RC1), Simple Telex (4.6 RC2), many legacy encodings, signed since 4.3 | No TSF integration; GPL blocks reuse; hook limits (elevated apps, anti-cheat); UX frozen in time; no plugins **[F]** |
| **EVKey** | Windows | closed | proprietary (unverified) | hook | Popular, frequent updates, gaming focus | Closed source, no audit; hook-based limits **[?]** |
| **OpenKey** | macOS, Windows, Linux | C++ | **GPL-3.0** | IMK (macOS), hook (Win) | Open source, familiar UX, 986★ | GPL; multi-platform glue is historically fragile; 2026 activity **[F]** |
| **ibus-bamboo** | Linux (IBus) | **Go** | **GPL-3.0** | IBus engine | 1.5k★, de-facto Linux default, active (pushed 2026-07) | GPL; GNOME-only effectively; Go runtime in the IME process; composition UX splits per app **[F]** |
| **fcitx5-lotus** | Linux (Fcitx 5) | C++ + Go (CGo) + privileged C server | **GPL-3.0** | Fcitx 5 addon | "Smooth" no-underline modes, uinput injection, emoji, per-app rules, very active | GPL; privileged `lotus-server` doing `/dev/uinput` injection is a security/complexity liability; C++ port of Go core **[F-2]** |
| **fcitx5-unikey** | Linux (Fcitx 5) | C++ + libunikey | GPL (libunikey) | Fcitx 5 addon | Wraps UniKey engine | GPL; inherits UniKey limits; packaging/upkeep lag **[F-2]** |
| **bamboo-core (Rust crate)** 0.7.0 | library | Rust | **MIT** | FFI / WASM / C API | MIT, zero-alloc core, delta updates, custom methods, legacy charsets, active (2026-12) | 10★, single-maintainer risk; engine-only, no composition/OS/UX layer **[F]** |
| **bamboo-core (Go)** | library | Go | MIT | library | Original engine used by IBus/Fcitx wrappers | Go runtime; MIT but older lineage **[F]** |
| **vi-rs** (`vi` crate 0.8.0) | library | Rust | MIT | library | Simple Vietnamese IME library, 121k downloads | Small scope, no delta/composition model **[F]** |
| **fcitx5-vnkey** | Linux (Fcitx 5) | **Rust** + thin C++ facade | Unlicense | Fcitx 5 addon | Proves the Rust-core + C++ facade pattern; tables generated from TSV | 1★, early; no Windows/macOS **[F]** |
| **InputKey** | Windows (TSF), Chrome extension | Rust (per description) | unverified | TSF text service | Proves Rust TSF feasibility; explicit boundary/correction policies | Licence/status unverified **[?]** |
| **Windows built-in Vietnamese** | Windows 10/11 | OS component | proprietary | TSF | Zero install, Telex + number-key layouts | Basic UX, no macros/dictionary, no per-app control **[F-2]** |
| **macOS built-in Vietnamese** | macOS | OS component | proprietary | IMK | Telex, Simple Telex, VIQR; zero install | No macros, weak customisation **[F-2]** |

## 3. What UniKey actually does (behavioural reference)

Observed/documented behaviour we must match or consciously improve:

- Methods: **Telex**, **VNI**, **VIQR**, plus **Simple Telex** since 4.6 RC2 (W is not converted to
  `ư` as the first key of a word; converted only after U/O/A). **[F]**
- Encodings: Unicode (precomposed & decomposed), TCVN3 (ABC), VNI-Windows, VIQR, VPS, VISCII,
  BK HCM1/2, Vietware, CP1258, UTF-8, NCR decimal/hex. **[F]**
- Per-app on/off (4.6 RC1) — the single most requested compatibility feature. **[F]**
- Macros, clipboard/file encoding conversion ("Toolkit"), hotkeys (Ctrl+Shift+F1..F9 family). **[F-2]**
- Implementation: keyboard hook, not TSF; signed binaries since 4.3; ships x86/x64/ARM64. **[F]**

Behaviours we must verify empirically (see [15](15-test-benchmark.md) §4) because documentation is
incomplete or contradictory:

| Question | Why it matters | Status |
|---|---|---|
| After `as` → `á`, what does one Backspace produce: `a`, `as`, or `á` minus tone? | Defines our backspace state machine and user expectations | **[?]** |
| Does `toans` place the tone correctly at word end, and what happens with `toanf` then `s`? | Tone-position priority when a tone key arrives late | **[?]** |
| `w` alone, `[`, `]` behaviour per method (Telex vs Simple Telex) | Method data correctness | Partially **[F]** (Simple Telex excludes `w`-initial and `[`/`]`) |
| Auto-restore / spell-check default states, and what "restore" emits | English-collision policy | **[?]** |
| Macro conflict precedence vs method output | Macro engine design | **[?]** |
| Behaviour in Excel formula bar, Chrome omnibox, Windows Terminal, VS Code | Compatibility matrix baseline | **[?]** |

UniKey is GPL-3.0: we may run it, record input/output pairs, and describe behaviour. We may not copy
code, tables, comments, or data files. **[F]**

## 4. Where the market is weak (our opportunity)

| Weakness | Evidence | Drakey response |
|---|---|---|
| Windows IMEs are hooks, not TSF | UniKey/EVKey implement `WH_KEYBOARD_LL`; Microsoft now blocks IMM32 IMEs and recommends TSF **[F]** | Native TSF text service (`03` §2) |
| Linux engines are GPL and framework-locked | ibus-bamboo (IBus only), fcitx5-lotus (Fcitx only), both GPL **[F]** | MIT core, both frameworks, thin adapters |
| Underline or ugly composition | Fcitx/IBus default preedit; Lotus ships "smooth" modes to avoid it **[F]** | Inline editing by default with safe fallback (ADR-0007) |
| Legacy encodings are half-broken | UniKey ships 16 charsets; Linux commits UTF-8 only **[F]** | Converter tool + honest platform matrix (ADR-0009) |
| No extension model | None of the incumbents has a plugin API | Data-defined methods now, WASM plugins later |
| Privacy claims are undocumented | No incumbent publishes a data-flow/threat model | Published threat model (`16`) |
| Maintenance concentrated in one person | UniKey, OpenKey, bamboo-core are effectively single-maintainer **[F]** | ADRs, tests, CI, docs, bus-factor plan (`19`) |

## 5. Market constraints we must respect

- **Habit is the moat.** Users will not relearn typing. Defaults must match UniKey/Windows behaviour;
  differences must be opt-in.
- **Two IMEs at once is the #1 support issue.** Duplicate diacritics ("tiêếng") happen when the OS IME
  and a third-party IME are both active. Our installer/diagnostics must detect and warn. **[F-2]**
- **Windows is the volume market**; Linux is a vocal, technical minority; macOS is small but
  high-expectation.
- **Trust is fragile.** IMEs are keyloggers by design. Any network call, telemetry, or cloud feature
  destroys the product's only real differentiator.

## 6. Competitive positioning statement

> Drakey is the first Vietnamese IME that is native on all three desktops (TSF / IBus+Fcitx 5 /
> InputMethodKit), MIT-licensed end to end, offline by construction, and built so that methods,
> encodings, and features are data and plugins rather than forks.

What we deliberately do **not** claim in v1: faster than UniKey (unmeasured), fewer bugs than
ibus-bamboo (unmeasured), support for every legacy font (converter only), or AI prediction.
