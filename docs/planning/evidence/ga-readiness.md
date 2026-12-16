# GA readiness (production-ready 1.0), assessed at code head `60df4e1` (2026-12-16 UTC)

**Verdict: not GA.** The repository is pre-alpha ([`SECURITY.md`](../../../SECURITY.md): "There are no
releases yet"). The 1.0 gate in [`20-criteria.md` §2](../../20-criteria.md) requires criteria P1 to P20, the
platform coverage of §2.1, and the phase gates of §4. Most of them need things that this repository does not
contain and that cannot be produced in a CI sandbox: the native platform adapters (TSF, IMK, IBus, Fcitx 5),
signed installers, a 25-application matrix on each platform, and 24-hour soaks. The settings frontend is now a
dependency-free CLI; the graphical settings shell, screen-reader/accessibility evidence, and candidate UI remain
unavailable.

This file records, for each criterion, what is met, what is only partly met, and what blocks the rest. A
criterion is marked **met** only with a test or a file in this repository that shows it. Nothing here is a
claim about a platform that has no adapter yet.

| # | Criterion (target) | Status | Evidence or blocker |
|---|---|---|---|
| P1 | Word-level correctness, 500-word corpus, ≥ 99.7 % | **Not met** | The method corpora exist (1,685 non-comment transcript rows across four methods, `crates/drakey-core/tests/data/`). The 500-word corpus does not exist in the repository, so the run cannot be made. |
| P2 | English false positives ≤ 0.1 % | **Not met** | Not measured. Telex and Simple Telex fail the English passthrough target M4 (documented non-goal, `22-implementation-status.md` §5). |
| P3 | App matrix, ≥ 25 apps per platform, 0 lost or duplicated keys | **Blocked** | Needs platform adapters and the applications on each OS. None exists yet. |
| P4 | Added latency p99 ≤ 4 ms | **Partly** | No TSF/host latency measurement exists. Four accepted portable-core paired comparisons against exact start SHA `509a23d` validate Telex/1.1M-key/checksum. Medians move in inconsistent directions; no stable performance gain is claimed. These measure neither TSF delivery nor host-app latency: no adapter. See `evidence/phase-2/windows-tsf-round-baseline-2026-12-16.md`. |
| P5 | RAM ≤ 25 MB for 10 host processes (Windows) | **Blocked** | No host process exists to measure. |
| P6 | Idle CPU 0 %, 0 timers | **Partly** | The engine and session have no clock, timer or I/O (`no_text_in_logs.rs` checks the library crates for network and I/O). Idle behaviour of an adapter is not measured. |
| P7 | 24 h soak per platform | **Blocked** | No adapter to soak. T-115's 10-minute soak is above its budget (`22-implementation-status.md` §5). |
| P8 | Upgrade from the previous release keeps the config | **Not met** | There is no previous release. The migration framework (T-201, ADR-0012) is not built; only schema 1 exists. |
| P9 | Rollback to the previous release | **Not met** | No release and no installer. |
| P10 | Crash and panic counters are 0 in matrix runs | **Blocked** | No matrix runs. The FFI guards every exported function with `catch_unwind` or a null check (37 of 37, checked in this round), so the library cannot unwind across the C ABI. |
| P11 | Secure fields never compose, learn or show candidates | **Partly** | The session refuses composition in secure fields; the linked C-host smoke checks secure pass-through/status and applies a Telex replacement round-trip. CI run `49757474185` passed on Ubuntu. Honouring the flag in each platform's text service is not built. |
| P12 | Logs text-free, verified by scan | **Partly** | A textual scan (`no_text_in_logs.rs`) runs in CI for the library crates. The CLI is excluded by design: it prints the typed text as its output. The scan is textual, not semantic. |
| P13 | No network calls except an explicit update check | **Met for the library, not for shipped binaries** | The library crates have no network or process code and no external dependencies (a CI test checks both). No update check exists, so none is made. |
| P14 | Security review of the FFI and the update path, issues closed | **Not met** | No independent review has been done. `SECURITY.md` describes the process. There is no update path. |
| P15 | Settings and candidates usable by keyboard and screen reader | **Partly** | `apps/settings` is a dependency-free text CLI; the graphical/native settings shell, screen-reader audit, and candidate UI are not built/evidenced. |
| P16 | SBOM and notices shipped with every artefact | **Partly** | `THIRD-PARTY-NOTICES.md` exists and states that nothing is bundled. No artefact exists, so no SBOM is generated. |
| P17 | Reproducible build verified for unsigned artefacts | **Blocked** | No artefacts. |
| P18 | Documentation complete, Vietnamese and English | **Partly** | [`docs/user-guide.md`](../../user-guide.md) now has English and Vietnamese guidance for the current CLI/settings preview. It is explicitly a pre-alpha guide; there are no native input-method installation, platform troubleshooting, or complete 1.0 user docs yet. |
| P19 | Support process: issue templates, triage labels, response expectations | **Partly** | Issue templates (bug, feature, configuration) and `CONTRIBUTING.md`, `GOVERNANCE.md`, `SECURITY.md` exist. The triage labels and response expectations are not yet set on the repository. |
| P20 | ≥ 30 % of beta users still active after two weeks | **Blocked** | No beta. |

## Platform coverage (§2.1)

| Platform | Status |
|---|---|
| Windows 10 1809+/11 (x86, x64, ARM64; signed) | Blocked: no TSF text service; no installer; no signing. |
| Linux (Ubuntu 22.04/24.04/26.04 GNOME IBus; Fedora KDE Fcitx 5; Arch; deb/rpm/AUR) | Blocked: no IBus or Fcitx 5 engine (T-302 and its Fcitx counterpart are not built). |
| macOS 13+ (universal binary, notarised pkg, no Accessibility permission) | Blocked: no InputMethodKit adapter. |

## Phase gates (§4)

- **Phase 0 → 1** needs D1–D7 decided. They are owner decisions (`21-open-decisions.md`) and are open.
- **Phase 1 → 2** needs TSF types in real applications, which is blocked (hardware and OS items, `T-006`).
- **Phase 2 → 3** needs the Windows beta criteria (M1–M26): M26 (30 minutes of real typing by a person) has
  not happened, and the matrix (M5–M9) is blocked.
- **Phases 3 to 5 and 1.0** need the platform work above.

## Human and owner items

- M26 and the human merge of this pull request are human acts. No merge is authorized before the user's goal time.
- D1–D7 remain open owner decisions (`21-open-decisions.md`). GitHub reports zero unresolved review threads. CodeRabbit check `153312865075` for code head `60df4e1` is queued; it is optional and non-blocking under the current task instruction. A queued review has not produced findings. Required maintainer approval remains outstanding. Do not merge before 10:00 UTC on 2026-12-16.
- Branch protection on `main` cannot be read with the available token (HTTP 403), so it is not verified.

## Review findings

Previous CodeRabbit threads were addressed or are outdated; the current PR query reports zero unresolved threads. CodeRabbit check `153312865075` for code head `60df4e1` is queued and has not produced an analysis. Per the current task instruction it is optional, not a blocker; a future review result can still be examined. Required maintainer sign-off remains pending. This is not GA evidence.

## Work recorded in this assessment

- Windows TSF priority: the A/B source SHA is frozen at the exact fresh-run start commit `509a23d`; portable-engine benchmark evidence is recorded, but no TSF code, registration, or app test exists yet.
- C ABI: the declaration-only header covers all 37 exported functions; compile-only header validation and the linked C-host runtime smoke passed in Ubuntu CI run `49757474185`, including secure pass-through/status and applying UTF-8 replacement deltas to form `việt`.
- Engine: the macro lookup costs nothing when no table is loaded (`expansion()` returns before copying keys).
- Files: the configuration, method and text-expansion files are read with a 1 MiB bound, checked before parsing.
- Parser: a deterministic corpus of hostile and generated inputs, including 4,096 levels of nesting, is refused
  without a panic or an overflow.
- Settings: eframe, clipboard, and bundled-font dependencies were removed; the CLI uses local crates and CI smoke-tests show/set/check/preview across Ubuntu, Windows, and macOS (run `49754039166` passed on the same settings source). License exceptions were withdrawn; `deny.toml` has none for those packages.
- Playground: duplicate Origin headers, invalid header-name characters and non-decimal Content-Length values
  are rejected, in addition to strict Host-authority checks.
- CI: same-repository PR summaries can carry bounded cross-target compiler details; fork builds retain downloadable
  artifacts, and the cookbook documents both paths. The standalone settings workflow now scopes `rust-cache` to
  `apps/settings -> target`; Ubuntu/Windows/macOS passed in run `49758896369`, and the prior macOS missing-cache-path
  annotation no longer appeared.
- CI artifacts: green test and cross-target jobs gate short-lived native release builds of `drakey` and
  `drakey-settings` for Ubuntu, Windows x64, macOS, and Windows ARM. Uploaded artifacts include a build
  manifest and are downloaded and smoke-tested on matching runners (run `49766081072`). They are unsigned
  CI outputs, not product releases; details and the Unix executable-bit verification fix are recorded in
  [`ci-build-artifacts-2026-12-16.md`](ci-build-artifacts-2026-12-16.md).
- Documentation: an English/Vietnamese pre-alpha user guide now covers the current preview, with its gaps stated.

These improve robustness and documentation. They do not make Drakey GA; P18 is only partly met, and the native
platform, installer, matrix, security-review, release, and human-evidence gates remain outstanding.
