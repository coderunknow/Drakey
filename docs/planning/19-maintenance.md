# 19 — Maintenance and extensibility

**Status:** Draft · **Date:** 2026-12-13
**Premise:** this project will be maintained by AI agents with light human review. Everything that lives
only in someone's head is a defect.

---

## 1. Ownership and cadence

| Role | Responsibility | Cadence |
|---|---|---|
| Owner (human) | Decisions in [21](21-open-decisions.md), signing keys, releases, legal | monthly + releases |
| Reviewer (human) | FFI/security PRs, native evidence, merge approval | per PR |
| AI agents | implementation, tests, docs, triage | continuous |
| Community | bug reports, method files, translations, packaging | continuous |

Standing meetings do not exist; the repository is the coordination surface:

- **Issue labels:** `area:core`, `area:windows`, `area:macos`, `area:linux`, `area:specs`, `risk`,
  `needs-native`, `blocked:decision`, `good-first-task`.
- **A PR is mergeable** when: tests pass, docs updated, licence clean, one human approval (two for
  FFI/security/update path), evidence attached for native changes.
- **A PR is too big** above ~400 hand-written lines; split it.

---

## 2. Platform churn calendar (what will break, and when)

| Platform | Churn | Owner action |
|---|---|---|
| Windows | TSF is stable; new Windows builds occasionally change ctfmon/AppContainer behaviour; ARM64 growth | Test each Windows feature update; keep 32-bit path alive |
| macOS | Annual major release; IMK rarely changes but Gatekeeper/notarisation rules tighten; SDK/arch changes | Re-run matrix each macOS major; keep Xcode/SDK current |
| Linux | Fcitx 5 ABI, IBus API additions, GTK/Qt IM behaviour, compositor protocols | Build against oldest+newest supported; runtime capability checks |
| Rust | 6-week releases; MSRV drift in dependencies | Pinned toolchain; monthly dependency bump PR; MSRV raise in a dedicated PR |
| Crates | Breaking releases (`windows`, `objc2`, `egui`, `zbus`) | Pin exact versions; upgrade deliberately with a changelog review |
| Unicode | New versions via `unicode-normalization` | Update with tests; Vietnamese repertoire is stable |

**Rule:** never break support for an OS version that is still vendor-supported. Drop older versions only
in a MAJOR release, with a migration note.

---

## 3. Dependency maintenance

1. Monthly: `cargo update`, `cargo-audit`, `cargo-deny`, run full test suite, measure binary size.
2. Any advisory: patch within 7 days for critical, 30 days otherwise; document exceptions.
3. Major upgrades (`windows` 0.x → 0.y, `egui`, `zbus`): one PR, no feature work mixed in.
4. Remove unused dependencies quarterly (`cargo-udeps` or manual `cargo tree` review).
5. Any new dependency needs a row in [06](06-rust-stack-and-licenses.md) and a licence check.

---

## 4. Extending the product (the three supported paths)

### 4.1 Add an input method

1. Write `data/methods/<id>.toml` ([08](08-spec-methods.md)).
2. Add ≥ 10 conformance cases to `tests/transcripts/`.
3. `drakey-cli method check` passes (schema, dead rules, conflicts).
4. Add display name translations; regenerate settings list (data-driven).
5. PR with the method file + tests + a short doc page.

**No code change is required.** If it is, extend the condition vocabulary with tests (reviewed).

### 4.2 Add an encoding

1. Add `data/charsets/<id>.toml` with source/provenance header.
2. Round-trip test for every mapped character; unmapped chars must fail explicitly.
3. If it is a legacy 8-bit encoding: document that it is converter-only (ADR-0009).
4. PR with table + tests + provenance.

### 4.3 Add a platform/frontend

1. New adapter crate that depends only on `drakey-ffi`/`drakey-session`.
2. Implement the adapter contract tests with a fake host.
3. Capability matrix entry in [03](03-platforms.md).
4. Native evidence file with recordings.
5. No business logic in the adapter; if you need some, the core API is missing something — fix the
   core first.

---

## 5. Documentation maintenance

| Doc | Update trigger |
|---|---|
| `03-platforms.md` | OS behaviour change, new framework version |
| `05-architecture.md` | Any module/boundary change (must be in the same PR) |
| `06-rust-stack.md` | Any dependency add/remove/upgrade |
| `08-spec-methods.md` | New method or rule kind |
| `09-spec-charset.md` | New charset |
| `12-adrs.md` | Any irreversible decision (new ADR, never edit old ones except status) |
| `15-test-benchmark.md` | New corpora, new measurement method |
| `21-open-decisions.md` | Decisions resolved (record date + owner) |

Docs are reviewed like code. A PR that changes behaviour without updating the relevant doc is not
mergeable.

---

## 6. Bus factor and knowledge capture

- Every non-obvious decision is an ADR with context and consequences.
- Every platform quirk is written in [03](03-platforms.md) with a source or a recording.
- Every measurement lives in `docs/planning/evidence/` with reproduction steps.
- No credentials in the repo; signing keys held by the owner with documented rotation.
- Onboarding path: this directory, then `05`, then the first PR labelled `good-first-task`.
- Succession: any maintainer should be able to ship a patch release by following
  [17 §9](17-packaging-release.md) without asking anyone.

---

## 7. Metrics for maintainability (reviewed quarterly)

| Metric | Target |
|---|---|
| Time to reproduce a user bug | ≤ 1 day |
| PR review turnaround | ≤ 2 days |
| Flaky CI rate | < 2 % |
| Test coverage of engine crates (decision logic) | ≥ 90 % |
| `unsafe` blocks | stable or decreasing; all documented |
| Open `needs-native` evidence items | 0 at release |
| Dependency age (oldest unpatched advisory) | 0 |
| Unresolved ADR proposals | 0 older than 30 days |

---

## 8. Deprecation and sunset rules

- A feature may be deprecated only in a MAJOR release, with a migration path and one release of warning.
- Method IDs, config keys and CLSIDs are forever (they are referenced by the OS and by users).
- If the project is ever abandoned: publish a final notice, keep the repo MIT and buildable, and
  document how to uninstall cleanly — an IME that cannot be removed is a liability.

---

## 9. Anti-goals for maintenance

- Do not "modernise" the architecture for fashion (rewrite in a new language, switch UI toolkit) without
  an ADR and measured benefit.
- Do not add background services, telemetry, or cloud dependencies to reduce maintenance; they increase
  it.
- Do not let a single platform's quirk leak into the core. Adapters absorb quirks; the core stays pure.
- Do not keep dead abstraction layers "for future flexibility". Today's extension points are the data
  formats and the C ABI; everything else is concrete.
