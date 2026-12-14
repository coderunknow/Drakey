# 20 — Quality gates: MVP, production-ready, long-term

**Status:** Draft · **Date:** 2026-12-13
**Rule:** a criterion is met only with evidence in `docs/planning/evidence/`. "It compiles" and "it works
on my machine" are not criteria.

---

## 1. MVP (first public release)

### 1.1 Scope

Windows x64 + x86, TSF text service, Telex / Simple Telex / VNI / VIQR, inline editing, per-app
enable/disable, settings app, signed installer. No candidates, no dictionary, no macros, no plugins.

### 1.2 Functional criteria

| # | Criterion | Evidence |
|---|---|---|
| M1 | All four methods pass their conformance corpora (≥ 200 cases each) | CI report |
| M2 | Tone placement (old + new styles) passes the orthography corpus | CI report |
| M3 | Backspace/Escape/repeat-to-cancel match the recorded policy for ≥ 95 % of cases | Recording + report |
| M4 | English passthrough false-positive rate ≤ 0.5 % on 2,000 words | Corpus run |
| M5 | Inline editing works in Notepad, Word, Chrome, Edge, VS Code, Windows Terminal | Matrix evidence |
| M6 | A 32-bit application types correctly | Matrix evidence |
| M7 | Per-app disable works for two named apps (game + IDE) | Evidence |
| M8 | Password fields never compose, never learn, never show candidates | Evidence |
| M9 | No keystroke lost or duplicated in the 25-app matrix | Matrix report |
| M10 | Settings changes (method, tone style, spell check) apply without restart | Evidence |
| M11 | Installer installs, upgrades and uninstalls cleanly (no leftover TIP/profile) | Script output |
| M12 | Uninstall removes everything it installed, or explicitly asks about user data | Script output |

### 1.3 Non-functional criteria

| # | Criterion | Target | Evidence |
|---|---|---|---|
| M13 | Added latency p99 in Word/Chrome | ≤ 8 ms | Benchmark table |
| M14 | Core p99 | ≤ 250 µs | Criterion report |
| M15 | Private RAM per host process | ≤ 4 MB | Measurement |
| M16 | Idle CPU | 0 % | 10-min measurement |
| M17 | Cold start to first key | ≤ 30 ms | Measurement |
| M18 | Installer size | ≤ 6 MB | Artefact |
| M19 | No host-app crash in 24 h soak | 0 | Soak log |
| M20 | No panic in 24 h fuzz | 0 | Fuzz log |

### 1.4 Quality/process criteria

| # | Criterion |
|---|---|
| M21 | CI green on Windows x64/x86/ARM64 build, Linux, macOS |
| M22 | `cargo-deny`: no forbidden licence, no advisory |
| M23 | Every method/charset data file has a provenance header |
| M24 | No text in any log (automated scan) |
| M25 | Docs: user guide (vi + en), troubleshooting, privacy statement |
| M26 | A human typed Vietnamese for 30 minutes using only Drakey and recorded the result |

**MVP is not "done" until M26 happens.** That is the only criterion that predicts adoption.

---

## 2. Production-ready 1.0

### 2.1 Platform coverage

| Platform | Requirement |
|---|---|
| Windows 10 1809+ / 11 | x86, x64, ARM64; per-user + machine-wide install; signed |
| Linux | Ubuntu 22.04/24.04/26.04 (GNOME, IBus), Fedora + KDE (Fcitx 5), Arch; deb/rpm/AUR |
| macOS 13+ | Universal binary, notarised pkg, input source appears, no Accessibility permission |

### 2.2 Criteria

| # | Criterion | Target |
|---|---|---|
| P1 | Word-level correctness on the 500-word corpus | ≥ 99.7 % |
| P2 | English false positives | ≤ 0.1 % |
| P3 | App matrix (≥ 25 apps per platform) | 0 lost/duplicated keys, 0 crashes |
| P4 | Latency p99 | ≤ 4 ms added |
| P5 | RAM (10 host processes, Windows) | ≤ 25 MB total |
| P6 | Idle CPU / background threads | 0 % / 0 timers |
| P7 | 24 h soak per platform | no leaks, no stuck composition |
| P8 | Upgrade from previous release with real config | no data loss |
| P9 | Rollback to previous release | works, config intact |
| P10 | Crash/panic counters | 0 in matrix runs |
| P11 | Secure fields on all platforms | no composition/learning |
| P12 | Logs | text-free, verified by scan |
| P13 | Network calls | none except explicit update check |
| P14 | Security review of FFI + update path | completed, issues closed |
| P15 | Accessibility | settings and candidates usable by keyboard + screen reader |
| P16 | SBOM + notices shipped | every artefact |
| P17 | Reproducible build | verified for unsigned artefacts |
| P18 | Documentation | complete, Vietnamese + English |
| P19 | Support process | issue templates, triage labels, response expectations |
| P20 | User-reported "it just works" | ≥ 30 % of beta users still active after 2 weeks |

### 2.3 What production-ready explicitly does **not** require

- Candidates, prediction, learning, macros, emoji, plugins, legacy encodings, clipboard history.
- Mobile, browser extension, cloud anything.
- Claims that we are faster than UniKey (unless measured and published).

---

## 3. Long-term (2+ years)

| Area | Long-term criterion |
|---|---|
| Architecture | A new platform frontend can be added in ≤ 3 PRs without touching the core |
| Methods | A user can add a method from the UI, no rebuild, no code review |
| Data | Dictionaries are user-managed, licence-clean, and never uploaded |
| Privacy | Public threat model maintained; no feature ever requires text to leave the device |
| Reliability | Crash-free sessions ≥ 99.9 % (measured locally via opt-in counters, never uploaded) |
| Maintenance | A new maintainer ships a patch release using only the docs |
| Community | ≥ 3 external contributors with merged PRs; ≥ 1 non-author release |
| Compatibility | Every supported OS version tested at each major release |
| Legacy | Legacy encodings available as a converter; live legacy typing only if proven safe |
| Extensibility | Plugin ABI stable for ≥ 2 minor releases; plugin authors can test without native code |
| Trust | Independent security review published; no incident involving user text |

---

## 4. Phase gate summary

| Gate | Must be true |
|---|---|
| Phase 0 → 1 | CI green on 3 OS; D1–D7 decided; docs merged |
| Phase 1 → 2 | Corpora pass; TSF types in real apps; skeletons proven; ADR-0005 reviewed |
| Phase 2 → 3 | Windows beta criteria (M1–M26 subset) met with evidence |
| Phase 3 → 4 | Linux matrix pass; no daemon crash in soak |
| Phase 4 → 5 | macOS notarised install works; matrix pass |
| Phase 5 → 1.0 | All production-ready criteria (P1–P20) met |
| 1.0 → post-1.0 | Stable for 30 days in public use; no critical bugs open |

---

## 5. Claim discipline

Before any public statement (README, website, release notes) containing a number or a comparative claim:

1. The number must exist in `docs/planning/evidence/` with hardware, OS, app versions, date.
2. The comparison must use the same harness and machine for both products.
3. "Faster/smaller/better than X" requires a measured, repeatable result — otherwise say "designed for"
   or "targets", never "is".

Violations are treated as bugs and reverted.

---

## 6. Current status against these criteria (2026-12-13)

| Area | State |
|---|---|
| Engine correctness (M1, M2) | Partially met: 1,685 golden rows (each method ≥ 200, M1 corpus floor met) agree with the Python model; the Rust engine has not run the corpus on all three OSes yet and there is no oracle comparison (T-116 needs `bamboo-core` from crates.io, which is outside the sandbox allowlist) — **not** a pass |
| English passthrough (M4) | Not met, and a **documented non-goal for the MVP** (owner decision, 2026-12-14): model measurement on 1,951 common English words gives Telex 55.30 %, Simple Telex 52.49 %, VIQR 0.36 % against ≤ 0.5 % ([evidence](evidence/phase-1/passthrough.md)). Telex and Simple Telex fail; the status doc says so |
| Latency (M14) | Not measured on reference hardware; `drakey bench` exists |
| Memory/CPU/startup (M15–M17) | Not measurable yet: no adapter, no resident process |
| App compatibility (M5–M9) | Not started: no TSF adapter |
| Privacy (M24) | Met by construction: no I/O, no network, no logging in the core; must be re-verified per adapter |
| CI (M21) | Met: three OSes, fmt/clippy/test/doc |
| Licence (M22) | Met: zero dependencies; `cargo-deny` runs in the `deny` workflow on every push and pull request |

Conclusion: **no MVP criterion is satisfied end-to-end**, and none can be until a platform adapter
exists. What exists is the portable half of Phase 1.
