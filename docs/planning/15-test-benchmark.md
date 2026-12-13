# 15 — Test, compatibility and benchmark plan

**Status:** Draft · **Date:** 2026-12-13
**Principle:** if it is not measured on the target OS with evidence stored in the repo, it is not done.
Cross-compilation and unit tests never prove IME behaviour.

---

## 1. Test levels

| Level | Runs where | What it proves | Gate |
|---|---|---|---|
| **Unit** | any OS, CI | pure functions (rules, tone placement, validation, charset) | every PR |
| **Golden transcripts** | any OS, CI | end-to-end key sequence → effect stream, per method | every PR |
| **Property** | any OS, CI | invariants (idempotence, bounded output, deletion ≤ inserted) | every PR |
| **Fuzz** | Linux CI (short), nightly (long) | no panic, no unbounded memory on arbitrary input | PR + nightly |
| **Differential oracle** | any OS, CI | agreement with an independent implementation (`bamboo-core`) | every PR |
| **Adapter contract** | any OS, CI | adapters map capabilities/effects correctly (fake host) | every PR |
| **Build matrix** | GitHub runners | compiles for x86/x64/ARM64 Windows, Linux, macOS | every PR |
| **Native IME** | real Windows/macOS/Linux devices | actually types in apps | each phase + release |
| **App compatibility** | real devices | no key loss, no crash, in 25+ apps | each release |
| **Performance** | reference hardware | latency/RAM/CPU/startup targets | each phase + release |
| **Security/dependency** | CI | no known advisories, licence allowlist, no network deps | every PR + weekly |
| **Soak** | real devices | 24 h stability, no leaks, no stuck states | each release |

---

## 2. Corpora

| Corpus | Content | Generated/hand-written | Purpose |
|---|---|---|---|
| `syllables.tsv` | Full onset × rime × tone inventory, all case variants | generated, reviewed | exhaustive correctness |
| `telex-*.jsonl` | ≥ 200 cases per method, incl. repeats, escapes, brackets, digits | hand-written + recorded | method conformance |
| `orthography.tsv` | `oa/oe/uy` old vs new; `gi`/`qu`; `ươ/uơ`; `iê/yê` | hand-written | tone placement |
| `english.tsv` | 2,000 common English words + code identifiers | hand-written/curated | false-positive rate |
| `emoji-mixed.tsv` | tokens interrupted by emoji/CJK/punctuation | hand-written | boundary safety |
| `unicode.tsv` | NFC/NFD pairs for every Vietnamese letter | generated | normalisation |
| `backspace.jsonl` | every prefix of every corpus word, plus double-backspace | generated | editing semantics |
| `recorded/unikey/*.jsonl` | human-recorded UniKey transcripts (Windows lab) | recorded | oracle |
| `recorded/bamboo/*.jsonl` | `bamboo-core` outputs | generated | differential |

Corpus files are versioned, with a header recording the tool/version that produced them. Recordings are
**data**, never copied source code (UniKey is GPL-3.0).

---

## 3. Golden transcript format

```jsonl
{"seq":1,"key":{"ch":"v"},"expect":{"consumed":true,"effects":[{"t":"insert","text":"v"}]}}
{"seq":2,"key":{"ch":"i"},"expect":{"consumed":true,"effects":[{"t":"insert","text":"i"}]}}
{"seq":9,"key":{"ch":"j"},"expect":{"consumed":true,"effects":[{"t":"replace","del":2,"text":"ệt"}]}}
```

Rules: one file per (method, mode); a test fails on any extra, missing, or reordered effect.

This format is executable today: `drakey replay <file.jsonl>` ([22](22-implementation-status.md)). Each
line may also carry `"expect": {"text": "..."}` to assert the pending word after that key, which is how
the seed file `crates/drakey-core/tests/data/telex.jsonl` is written (progressive state, no recorder
needed). A change to
expected output requires a PR that explains the behavioural change and updates the docs.

---

## 4. Recorded UniKey behaviour (must be done by a human)

UniKey is the behavioural oracle, not a dependency. Procedure:

1. Windows 11 lab machine, UniKey 4.6 RC2 (x64), Unicode, Telex (then Simple Telex/VNI/VIQR).
2. A recorder app (plain Win32 edit control, logging WM_KEYDOWN timestamps and final text) or a
   screencast for cases that cannot be logged.
3. Feed each case from `recorded/cases.tsv`, capture the final text **and** intermediate text where
   visible.
4. Store as JSONL with UniKey version, build, OS build, input method, tone style, and the recorder's
   own version.

Questions to answer (currently **[?]**, see [02 §3](02-market-and-competitors.md)):

| # | Question | Decision it unlocks |
|---|---|---|
| Q1 | `as` → `á`, then Backspace → ? | `backspace` policy default |
| Q2 | `toanf` then `s` → ? | tone replacement semantics |
| Q3 | `w`, `[`, `]` per method | method tables |
| Q4 | `z` on a word with no tone | literal vs no-op |
| Q5 | Macro vs method precedence | macro engine |
| Q6 | Excel/Chrome/VS Code behaviour with inline edits | denylist |

**Until Q1–Q6 are recorded, the affected behaviour is configurable and marked provisional.**

---

## 5. Differential oracle (`bamboo-core`)

- `bamboo-core` 0.7.0 (MIT) as a **dev-dependency only**. **[F]**
- Harness feeds identical key streams to both engines and diffs final text.
- Metrics: exact-match %, per-method, per-category (tone-at-end, repeats, casing, `ươ` rimes).
- Disagreements are triaged: ours wrong / theirs wrong / unspecified (both acceptable).
- No production code depends on it unless ADR-0005's escape hatch is invoked.

---

## 6. App compatibility matrix (native, human-run)

Record OS build, app version, method, tone style, and pass/fail + screenshot per row.

| Category | Windows | macOS | Linux |
|---|---|---|---|
| Editors | Notepad, Notepad++, VS Code, Sublime, JetBrains IDE, Word, Excel | TextEdit, Pages, Xcode, VS Code | gedit/Kate, VS Code, LibreOffice |
| Browsers | Chrome, Edge, Firefox, Brave | Safari, Chrome, Firefox | Firefox, Chromium, Chrome |
| Chat | Zalo, Telegram, Discord, Slack, Teams | Messages, Slack, Discord | Slack, Discord, Telegram |
| Terminals | Windows Terminal, cmd, PowerShell | Terminal, iTerm2 | GNOME Terminal, Konsole, kitty, alacritty |
| Special | Windows Search, Settings, Run dialog, UAC prompt (no composition), 32-bit app | Spotlight, secure fields, password managers | XWayland apps, Electron apps, WPS Office |
| Games | one Unreal title, one Unity title (expect: keys pass through, no composition) | — | one SDL game |

Pass criteria: correct Vietnamese per corpus; no duplicated/lost keys; no stuck composition; no crash;
Escape/Backspace behave; per-app disable works.

---

## 7. Performance: definitions

| Metric | Definition | How measured |
|---|---|---|
| **Core latency** | `drakey_session_key` wall time | `criterion`/instrumented harness, p50/p99/p999 over ≥ 100k synthetic keys on the reference laptop |
| **Added adapter latency** | OnKeyDown → last text-insert API call returns | ETW (Windows), `os_signpost` (macOS), `perf`/instrumentation (Linux), in a test app we control |
| **End-to-end key→glyph** | physical key event → pixels changed | external 240 fps camera or `PresentMon` + screen capture; used as a sanity check, not the primary gate |
| **Throughput** | keys processed per second (replay, single core) | CLI bench |
| **Cold start (Windows)** | DLL load + `Activate` + first key handled | ETW/`LoadLibrary` timing in a test host |
| **Cold start (macOS/Linux)** | process start → first commit | harness |
| **RAM** | private working set per host process; total with 10 processes | Task Manager/`GetProcessMemoryInfo`, `footprint`, `smaps_rollup` |
| **Idle CPU** | CPU time over 10 min with no input | OS counters (must be ~0) |
| **Package size** | installer + installed bytes | release artefacts |
| **Dictionary load/lookup** | mmap open, first/steady lookup | bench |

**Reference hardware (fixed, documented):** one Windows 11 x64 laptop (4–8 core, 16 GB, SSD), one
Apple Silicon Mac, one Linux x64 laptop. Record CPU model, OS build, power plan, and background load.

**Latency targets (provisional [A], justified below):**

| Metric | Target | Stretch |
|---|---|---|
| Core p99 | ≤ 250 µs | ≤ 100 µs |
| Added adapter p99 (Windows, Word/Chrome) | ≤ 8 ms | ≤ 4 ms |
| End-to-end p99 | ≤ 30 ms | ≤ 20 ms |
| Throughput | ≥ 20k keys/s | ≥ 50k keys/s |
| Cold start (Windows, first key) | ≤ 30 ms | ≤ 15 ms |
| Private RAM per host process | ≤ 4 MB | ≤ 2 MB |
| Idle CPU | 0 % | 0 % |
| Package (Windows installer) | ≤ 6 MB | ≤ 4 MB |

Justification: measured end-to-end typing latency in normal desktop use is around 20 ms, and users
report higher effort/frustration when latency is added beyond that; classic perception thresholds are
~100 ms for multi-keystroke and ~165 ms for single-keystroke feedback. An IME that adds < 8 ms p99 is
inside the noise of the rest of the stack. **[F]** (See references: ACM 2024 latency study; Boyle &
Lanzetta 1984.)

---

## 8. Benchmarking UniKey (baseline)

Same harness, same machine, same apps:

1. Record key→glyph for 500 words with Drakey and with UniKey 4.6 RC2 (Telex, Unicode).
2. Measure RAM/CPU with the same tool (`GetProcessMemoryInfo` for UniKey's process; ours is in-host, so
   report both "per host process" and "system total delta").
3. Record installer size and install time.
4. Record startup-to-first-key (UniKey tray app vs our TSF service).

Output: a table in `docs/planning/evidence/bench-<date>.md`. **No public claim may cite a number that is
not in that file.**

The current CI-only CLI A/B procedure is a regression tripwire, not a substitute for the reference-device
protocol above: it uses release builds, Telex, 20,000 iterations, five paired trials, and compares the
candidate against both the frozen pre-change SHA and the latest preceding successful CI SHA. Trial order
alternates; checksum equality guards against workload drift. Raw JSON and toolchain metadata are retained
as a GitHub artifact for 90 days. Two independent runs of the key-emission replay reuse showed about
21–22% lower whole-run time, 25–29% lower p50/p90, and 28–32% lower p99 versus the immediately preceding
implementation. Maximum samples remain noisy; this is a measured CLI workload improvement on shared
runners, not a reference-hardware or native IME claim. Exact values and limits are in
[`evidence/phase-0/benchmark-ab.md`](evidence/phase-0/benchmark-ab.md).

---

## 9. CI vs native: what runs where

| Check | GitHub CI | Human/native lab |
|---|---|---|
| Unit/property/golden/fuzz/differential | ✅ | — |
| Build all targets | ✅ | — |
| Adapter contract tests with fake host | ✅ | — |
| Windows TSF in Notepad/Word/Chrome | ❌ | ✅ |
| 32-bit app, ARM device, elevated app, UAC | ❌ | ✅ |
| macOS input source appears, notarisation install | ❌ | ✅ |
| GNOME/KDE Wayland, terminals, Electron flags | ❌ (headless partial) | ✅ |
| Performance numbers | ❌ (shared runners) | ✅ reference hardware |
| Signing/notarisation | build only, no secrets in PRs | ✅ release |
| Dependency audit | ✅ | — |

CI matrix: `ubuntu-22.04`, `ubuntu-24.04`, `ubuntu-26.04`, `windows-latest` (x64), Windows x86 build
(cross), `windows-11-arm` (build only initially), `macos-latest` (arm64), `macos-15-intel`.
Public repositories get free, unlimited standard runners. **[F]**

---

## 10. Evidence format (required for phase exits)

`docs/planning/evidence/<phase>/<topic>.md` containing:

- date, OS build, hardware, app versions, build hash;
- exact steps to reproduce;
- raw numbers or pass/fail table;
- screenshots/video for UI behaviour;
- known deviations and their tickets.

A phase cannot exit on "it works on my machine" without this file.

---

## 11. Dependency and supply-chain tests

- `cargo-audit` (RustSec) — fail on vulnerability/unsound/yanked.
- `cargo-deny` — licence allowlist, duplicate versions, banned crates (`reqwest`, `hyper`, `ureq` in
  engine deps).
- Grep gate: engine crates must not reference networking modules.
- SBOM generated per release (CycloneDX or SPDX).
- Weekly scheduled audit job; results triaged in issues (no auto-merge).

---

## 12. Release-gate summary (checklist)

- [ ] All corpora pass; agreement report updated.
- [ ] Fuzz 24 h clean.
- [ ] Native matrix rows complete with evidence.
- [ ] Performance table measured and within targets (or a written exception).
- [ ] No host-app crash in 24 h soak.
- [ ] Logs contain no user text (automated scan).
- [ ] Licence/SBOM updated; no forbidden licences.
- [ ] Upgrade and downgrade from previous version tested with real config files.
- [ ] Uninstall leaves no TIP/profile/files.
- [ ] Privacy statement matches observed behaviour.
