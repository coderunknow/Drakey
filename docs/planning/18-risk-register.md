# 18 — Risk register

**Status:** Draft · **Date:** 2026-12-13 · **Review:** every phase exit and every release
Scale: Likelihood/Impact = Low / Medium / High. Residual = after mitigation.

---

## Top risks

| ID | Risk | L | I | Mitigation | Trigger / early warning | Residual |
|---|---|---|---|---|---|---|
| **R1** | Vietnamese orthography edge cases are wrong (tone position, `ươ/uơ`, repeats, casing) | H | H | Large corpora, recorded UniKey oracle, differential testing vs `bamboo-core`, per-method conformance gates | Disagreement rate > 1 % in Phase 1 report | M |
| **R2** | A crash in the Windows TSF DLL kills the user's application (Word/Excel) | M | **H** | `catch_unwind` on every entry, no panics in `DllMain`, no I/O on key path, fail-open, crash-loop breaker, no `panic=abort` in adapters | Any host crash in the matrix run | L–M |
| **R3** | Memory blow-up: one dictionary copy per host process on Windows | H (if ignored) | H | Read-only mmap (OS-shared pages), no per-process dictionary heap, measured RSS gate | RSS per process > 4 MB above baseline | L |
| **R4** | TSF cannot serve an important app class (some games, odd toolkits, null document manager) | M | M | CUAS covers IMM32 apps; honour compartments; per-app disable; document limits; do not add a hook | Matrix reveals ≥ 3 unsupported popular apps | M |
| **R5** | macOS signing/notarisation or IMK packaging blocks distribution | M | H | Notarise early (Phase 1 skeleton is unsigned, Phase 4 signs), non-relocatable pkg, document logout requirement | Gatekeeper rejection / input source missing | L |
| **R6** | Linux fragmentation (GNOME vs KDE, Wayland protocol gaps, terminals, Electron) | H | M | IBus + Fcitx 5 both; capability-driven degradation; documented per-app limits; no Flatpak claims | More than 20 % of matrix rows failing | M |
| **R7** | Pressure to add a keyboard hook "for compatibility" | M | H | ADR-0002 stands; a hook requires a new ADR, threat-model update and explicit user opt-in per app | Feature request without evidence | L |
| **R8** | GPL contamination from reference implementations | M | **H** (legal) | Clean-room rule, no copying code/tables, licence CI, recorded behavioural transcripts only, `bamboo-core` MIT as oracle | Any file with unclear provenance | L |
| **R9** | Dictionary/word-list licence blocks completion/prediction | H | M | MVP ships no dictionary (ADR-0008); rule-based validation; licence gate before Phase 6 | No permissive list found by Phase 4 | M |
| **R10** | Bus factor = 1 (single maintainer, AI-driven development) | M | H | ADRs, specs, tests, CI, no tribal knowledge, documented release process, contributor guide | No external contributor after 6 months | M |
| **R11** | Scope creep (cloud, AI, mobile, plugins) before 1.0 | H | M | MVP cut line in [13](13-features.md), rejected-features list, phase exit criteria | New feature without an ADR | M |
| **R12** | CI cannot prove native IME behaviour; regressions ship | **H** | H | Mandatory human evidence files per phase, compatibility matrix, release checklist, no "works on CI" claims | Phase exit attempted without evidence | M |
| **R13** | Code-signing cost/identity unavailable | M | M | Plan for unsigned beta with warnings, budget request, EV/OV decision (D6) | SmartScreen blocks downloads | M |
| **R14** | Performance regressions over time | M | M | Benchmarks in CI (relative), reference-hardware runs per release, budgets in [15](15-test-benchmark.md) | p99 > target for 2 releases | L |
| **R15** | Privacy incident (text in logs, telemetry added, leak via plugin) | L | **H** | No network in engine, structured logging only, sandbox, review checklist, public commitments | Any network call in engine PR | L |
| **R16** | Fcitx 5 C++ ABI churn breaks the addon each release | H | M | Thin facade, build against multiple fcitx versions, runtime checks, pin minimum version | Addon fails to load after distro update | M |
| **R17** | Windows ARM64 or 32-bit gaps | M | M | Build all three arches from day one; test on real 32-bit app and ARM device | Missing arch in release artefacts | L |
| **R18** | Users do not switch (habit, trust, "good enough" built-in) | H | H | Match UniKey defaults, no underline, per-app control, importable settings, clear privacy story, low-friction installer | Beta retention < 30 % after 2 weeks | H (market risk) |
| **R19** | Legal/compliance issues in distribution (notices, data rules) | L | M | SBOM + notices shipped, no data collection, legal review before 1.0 | Missing notices in installer | L |
| **R20** | Over-engineering (plugins, daemons, abstractions) before product-market fit | M | M | Phase gates, "no premature abstraction" rule, MVP cut line | Any component without a shipping consumer | M |

---

## Detailed mitigations for the top five

### R1 — Orthography correctness

- Generate the full syllable inventory; assert counts in tests (no hand-maintained lists).
- Record UniKey transcripts for every scenario in [15 §4](15-test-benchmark.md).
- Differential-test against `bamboo-core` (MIT, dev-only) and triage every disagreement.
- Any behaviour change requires a transcript update + doc note; no silent drift.
- Exit gate: ≥ 99 % agreement in Phase 1, ≥ 99.7 % on the 500-word corpus at 1.0.

### R2 — Windows crash blast radius

- C ABI: every entry `catch_unwind`; no `unwrap`/`expect`/indexing in adapter hot paths (clippy lints
  `unwrap_used`, `indexing_slicing` denied in adapter crates).
- No allocation-heavy work in `DllMain`; no file I/O or locks on the key path.
- Panic counters per process; after 3, engine disables itself and passes keys through.
- Native matrix includes long editing sessions and rapid focus switching.

### R3 — Windows memory

- Single immutable dictionary file, `mmap` read-only; no per-process parse into heap.
- Journal read lazily, capped at 4 MB, loaded off the key path.
- Measure with 10 host processes open simultaneously; gate at 4 MB private/process.
- If mmap sharing is insufficient, fall back to a broker process (documented in [05 §14](05-architecture.md)).

### R4 — Compatibility gaps

- Track every unsupported app with OS build, app version, and reason.
- Prefer platform signals (compartments, InputScope, content type) over app-name lists.
- Per-app disable is the escape hatch users already expect (UniKey 4.6 RC1 parity).
- Revisit only with measured evidence; no hooks by default.

### R6 — Linux fragmentation

- Two frontends, one core, one config.
- Test matrix pinned to distro versions (Ubuntu 22.04/24.04/26.04, Fedora current, Arch).
- Document the known GTK4/Chromium/terminal caveats rather than pretending they do not exist.
- Fail gracefully: if surrounding text is unavailable, switch to preedit; if the addon cannot load,
  the desktop keeps its previous IME.

---

## Risk review process

1. Every phase exit: update L/I, add new risks, close retired ones.
2. Every release: check R2, R3, R14, R15 explicitly.
3. Any new external dependency: check R8, R15.
4. Any new platform: check R5/R6/R17 equivalents.
5. Risks are never deleted, only closed with a note and a date.

---

## Risks we accept (and say so publicly)

| Accepted risk | Why |
|---|---|
| Some games/apps will not support composition | Platform limitation; forcing it (hooks) is worse |
| Terminals on Wayland may not show preedit | Client limitation; documented |
| No legacy live typing in v1 | Architectural integrity (ADR-0009) |
| No cloud features | Privacy is absolute |
| Settings UI is not native-looking | One maintainable codebase (ADR-0011) |
| Market may prefer the built-in IME | Product risk, not engineering risk; mitigated by UX parity |
