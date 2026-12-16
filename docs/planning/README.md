# Drakey — Planning Documentation

**Status:** Draft for human review · **Updated:** 2026-12-15 · **Branch:** `arena/0976fe44-drakey` · **Repo state:** pre-alpha portable engine, CLI and settings preview; see [22](22-implementation-status.md) for current implementation status.

This directory is the implementation contract for Drakey: a Vietnamese-only, extensible input method
engine (IME) for Windows, Linux and macOS, written Rust-first, offline-only, MIT-licensed.

These documents are the contract; the code that now implements part of it lives in `crates/` and is
tracked against it in [22-implementation-status.md](22-implementation-status.md). The goal remains that a
competent AI agent (or a new human maintainer) can continue without re-discovering scope, architecture,
constraints, dependencies, or sequencing.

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
| 22 | [Implementation status](22-implementation-status.md) | What is actually built, tested, deviating, and next |
| 24 | [Cookbook](24-cookbook.md) | Step-by-step recipes: transcript, method rule, CLI, adapter, CI triage |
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

## Historical repository snapshot (2026-12-13)

- At that date, the repository had one commit containing only `LICENSE` (MIT, "Copyright (c) 2026 Benchs");
  it had no source, tests, CI, issues or pull requests. **[F]**
- The initial implementation added `docs/planning/` and a Rust core, CLI, C ABI, and three-OS CI. This is a
  historical description, not the current repository inventory.
- No platform adapter exists today (no TSF, IMK, IBus or Fcitx 5 code), so nothing has been tested inside a
  real OS text field. See [22](22-implementation-status.md) §2 and §5.
- The root and separate settings workspaces use only local crates; settings is a dependency-free CLI. The former GUI, clipboard, and bundled-font stack was removed under ADR-0015. The core is `std`-only and `unsafe`-free.

## What the initial PR was, and was not

It was a **docs + first-implementation** pull request: it added the planning set and the portable engine
core with tests and CI. The repository is still not a shippable IME: there is no installer or OS integration,
and the orthography has not yet been compared against recorded UniKey behaviour.

It must not be merged until the owner has reviewed [21-open-decisions.md](21-open-decisions.md); those
decisions still change Phase 1's remaining work.
