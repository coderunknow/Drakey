# Drakey — Planning Documentation

**Status:** Draft for human review · **Date:** 2026-12-13 · **Branch:** `arena/e386448e-drakey` · **Repo state:** empty except `LICENSE` (MIT)

This directory is the implementation contract for Drakey: a Vietnamese-only, extensible input method
engine (IME) for Windows, Linux and macOS, written Rust-first, offline-only, MIT-licensed.

Nothing here is code. The goal is that a competent AI agent (or a new human maintainer) can start work
without re-discovering scope, architecture, constraints, dependencies, or sequencing.

---

## How to read this set

| # | Document | Answers |
|---|---|---|
| 00 | [Vision and scope](00-vision-and-scope.md) | What are we building, for whom, what is out of scope? |
| 01 | [Repo audit](01-repo-audit.md) | What exists today, what is missing, what are the hard constraints? |
| 02 | [Market and competitors](02-market-and-competitors.md) | Who else ships Vietnamese IMEs, on what stack, with what gaps? |
| 03 | [Platform matrix](03-platforms.md) | How does each OS accept text, and what can break? |
| 04 | [Architecture options](04-architecture-options.md) | What architectures were considered, and how do they compare? |
| 05 | [Architecture decision](05-architecture.md) | Chosen design, module rules, contracts, threading, FFI, recovery |
| 06 | [Rust stack and licenses](06-rust-stack-and-licenses.md) | Which crates, which licenses, which risks, which are rejected |
| 07 | [Engine and composition spec](07-spec-engine.md) | Key → effect contract, token state machine, backspace/correction semantics |
| 08 | [Input method spec](08-spec-methods.md) | Telex / Simple Telex / VNI / VIQR / custom methods as data |
| 09 | [Charset and text spec](09-spec-charset.md) | Internal model, Unicode, legacy encodings, normalization |
| 10 | [Dictionary and learning spec](10-spec-dictionary.md) | On-disk formats, mmap dictionary, learning journal, privacy rules |
| 11 | [Plugin ABI spec](11-spec-plugin-abi.md) | WASM plugin ABI v1, capabilities, versioning, permissions |
| 12 | [ADRs](12-adrs.md) | The decisions, with context and consequences |
| 13 | [Feature list](13-features.md) | Full prioritised backlog, MVP cut line |
| 14 | [Roadmap](14-roadmap.md) | Phases, milestones, dependencies, PR-sized tasks, exit criteria |
| 15 | [Test and benchmark plan](15-test-benchmark.md) | Corpora, oracles, compatibility matrix, performance method and targets |
| 16 | [Privacy and security](16-privacy-security.md) | Threat model, data flows, secure fields, supply chain |
| 17 | [Packaging, release and updates](17-packaging-release.md) | Installers, signing, notarisation, updates, rollback, migration |
| 18 | [Risk register](18-risk-register.md) | Risks, likelihood, impact, mitigations, owners |
| 19 | [Maintenance and extensibility](19-maintenance.md) | How this stays alive for 10 years |
| 20 | [Quality gates and criteria](20-criteria.md) | MVP, production-ready and long-term acceptance criteria |
| 21 | [Open decisions](21-open-decisions.md) | What humans must decide, and by when |
| — | [References](references.md) | Every source, with date accessed |

Reading order for an implementer: **05 → 07 → 08 → 09 → 14 → 15**. Reading order for a reviewer:
**00 → 01 → 04 → 05 → 20 → 21**.

---

## Conventions used in these documents

Every non-obvious statement is tagged:

- **[F]** — *fact*, backed by a citation in [references.md](references.md). If the source is secondary
  (vendor blog, community wiki), it is marked **[F-2]**.
- **[A]** — *advice / our design decision*. Defensible engineering judgement, not an external fact.
- **[?]** — *unknown*. Must be resolved by experiment or measurement before it is relied upon. Listed
  again in [21-open-decisions.md](21-open-decisions.md).

Numbers labelled *provisional target* are engineering budgets, not measured results. Every provisional
target has a matching measurement task in [15-test-benchmark.md](15-test-benchmark.md); a target that
has never been measured must not appear in user-facing claims.

**Rule:** never upgrade a **[?]** to a **[F]** without a source or a recorded measurement in
`docs/planning/evidence/`.

---

## Decisions in one page

| ID | Decision | Status |
|---|---|---|
| ADR-0001 | Rust core linked in-process into thin native shells; no daemon, no network | Accepted |
| ADR-0002 | Windows: TSF text service, per-architecture DLLs; no keyboard hook in MVP | Accepted |
| ADR-0003 | macOS: InputMethodKit app bundle + Rust static library | Accepted |
| ADR-0004 | Linux: integrate with IBus and Fcitx 5, never with raw Wayland protocols | Accepted |
| ADR-0005 | Own the engine; use `bamboo-core` (MIT) only as a test oracle, with a time-boxed adoption escape hatch | Proposed (human sign-off) |
| ADR-0006 | Methods are data, not code; charset is a separate transform stage | Accepted |
| ADR-0007 | Inline (no-underline) editing is the default UX, with preedit as fallback | Accepted |
| ADR-0008 | No bundled dictionary in MVP; rule-based syllable validation only | Accepted |
| ADR-0009 | Unicode-only output in v1; legacy encodings ship as a converter, not an IME output | Accepted |
| ADR-0010 | Plugins are sandboxed WASM, phased after 1.0 | Accepted |
| ADR-0011 | Settings UI is one Rust codebase (egui), not a webview | Proposed |
| ADR-0012 | Single config format (TOML) with explicit schema version and migration | Accepted |

Full rationale: [12-adrs.md](12-adrs.md).

---

## Non-negotiables (restated so they are not lost)

1. **Privacy is absolute.** Typed text, keystrokes, clipboard content, personal dictionaries and
   surrounding text never leave the device. There is no telemetry of text, no cloud prediction, no
   "improve the product" upload. See [16](16-privacy-security.md).
2. **No GPL code.** UniKey is GPL-3.0 and is a *behavioural* reference only. Copying code, comments,
   or generated tables from UniKey, OpenKey, ibus-bamboo, fcitx5-lotus, or fcitx5-unikey into this
   repository is prohibited. See [06](06-rust-stack-and-licenses.md).
3. **No fake completion.** A phase is done when its exit criteria in [20](20-criteria.md) are met with
   recorded evidence, not when the code compiles.
4. **Rust first.** Native code exists only where the OS requires it, behind the versioned C ABI in
   [05 §7](05-architecture.md) and each boundary is documented and tested.

---

## Current repository status (fact)

- One commit (`45a0262`), one file (`LICENSE`, MIT, "Copyright (c) 2026 Benchs"). **[F]**
- No source, tests, CI, issues, or pull requests. 0 stars, public, default branch `main`. **[F]**
- Repo description: "A blazingly fast, lightweight Vietnamese Input Method Engine (IME) written in
  Rust." **[F]**
- Consequences and gaps: [01-repo-audit.md](01-repo-audit.md).

## What this PR is, and is not

This is a **docs-only** pull request. It does not add code, CI, or packaging. It must not be merged
until the human owner has reviewed [21-open-decisions.md](21-open-decisions.md); the decisions listed
there change the contents of Phase 1.
