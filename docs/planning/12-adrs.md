# 12 — Architecture Decision Records

**Status:** Draft · **Date:** 2026-12-13
Format: Context → Decision → Consequences → Revisit trigger. Executable ADRs live here so review can
happen in one pass; they should later be split into `docs/adr/NNNN-*.md` (see [01 §6](01-repo-audit.md)).

---

## ADR-0001 — Rust core linked in-process into thin native shells; no daemon on the key path

**Status:** Accepted

**Context.** Windows only accepts TSF text services; TSF services are in-proc COM DLLs. macOS and
Linux can host engines in a separate process, but a daemon introduces synchronous IPC on the key path,
startup ordering, and a new local attack surface. The product priority puts maintainability first and
latency third; privacy is absolute.

**Decision.** Implement the engine as a pure Rust library. Link it into (a) the Windows TSF DLL,
(b) the fcitx5 addon process, (c) the macOS IMK app, and (d) the IBus engine process (pure Rust
binary). No engine daemon. Shared *immutable* data via mmap on Windows.

**Consequences.**
- + Lowest latency, no IPC failure modes, no session daemon.
- − A crash on Windows can take down the host app → strict panic containment and fail-open.
- − Dictionary memory must be shared via mmap, not per-process copies.
- − Each platform ships its own binary.

**Revisit if:** in-proc RSS or crash stats are unacceptable (R2/R3 in [18](18-risk-register.md)).

---

## ADR-0002 — Windows: TSF text service, per-architecture DLLs; no keyboard hook in v1

**Status:** Accepted

**Context.** Microsoft blocks IMM32-based IMEs and directs developers to TSF. **[F]** Hooks are used by
UniKey/EVKey but are blocked by UIPI, tripped by anti-cheat, require Accessibility-like power, and
cannot read the target text. TSF reaches Win32, UWP and Electron apps (IMM32 apps via CUAS). **[F]**

**Decision.** Ship a TSF text service in x86, x64 and ARM64; register per architecture; implement
compartments (`KEYBOARD_DISABLED`, `KEYBOARD_OPENCLOSE`), InputScope password detection and the
standard TIP categories. No hook.

**Consequences.**
- + Sanctioned, future-proof, works in elevated apps, no injection.
- − Must keep three binaries; 32-bit apps fail silently if the 32-bit DLL is missing.
- − Host-app crash blast radius (mitigated).
- − Some apps that ignore TSF remain unsupported; documented, not hacked around.

**Revisit if:** a measured app class cannot be served and users accept an opt-in compatibility mode (R7).

---

## ADR-0003 — macOS: InputMethodKit app bundle + Rust static library

**Status:** Accepted

**Context.** IMK is Apple's supported API for input methods since 10.5, integrates with the Text
Services Manager, needs no Accessibility permission, and is the only way to appear as an input source.
**[F]**

**Decision.** Build a `.app` with a Swift/ObjC shell owning `IMKServer`/`IMKInputController` and the
candidate panel, linking a Rust `staticlib` through the C ABI. Sign with Developer ID, notarise, staple.

**Consequences.**
- + Native, safe, private, no special permissions.
- − Two languages in one product; Swift/ObjC shell must stay thin.
- − Notarisation and packaging overhead; Apple Developer account required.

**Revisit if:** the hardened runtime blocks something we need (unlikely for a static library).

---

## ADR-0004 — Linux: integrate with IBus and Fcitx 5, never raw Wayland protocols

**Status:** Accepted

**Context.** GNOME does not implement Wayland's `input-method` protocol; Fcitx 5 on GNOME needs
Kimpanel for popups, while IBus is GNOME-native. GTK 4 ignores `GTK_IM_MODULE` on Wayland. Raw
`zwp_input_method_v2` is experimental and compositor-specific. **[F]**

**Decision.** Ship two thin frontends over one core: an IBus engine (Rust, D-Bus via `zbus`, covers
GNOME) and a Fcitx 5 addon (thin C++ facade, covers KDE/power users). Do not implement a Wayland
input-method client in v1.

**Consequences.**
- + Covers the two desktops people actually use; no C dependency for IBus.
- − Two Linux integrations to maintain; Fcitx C++ ABI churn.
- − Neither covers every terminal/Electron case; documented per app.

**Revisit if:** a compositor-agnostic Wayland IME protocol becomes widely implemented.

---

## ADR-0005 — Own the engine; use `bamboo-core` (MIT) as a test oracle only (escape hatch defined)

**Status:** **Proposed — human sign-off required**

**Context.** `bamboo-core` (Rust, MIT, 0.7.0) already solves hard orthography and composition problems
(zero-alloc, delta updates, custom methods, legacy charset tables, `ươ`/`uơ` nuances). **[F]** Adopting
it would save months. But the product needs candidates, prediction, plugins and per-app policy that
bamboo-core does not model, and its bus factor is one maintainer with 10 stars. **[F]**

**Decision.** Build `drakey-core` ourselves, with `bamboo-core` as a *dev-dependency oracle* for
differential tests. Define a measurable escape hatch: if, at the end of Phase 1's orthography
milestone, our core does not reach ≥ 99.5 % agreement with a 2,000-case recorded corpus **and** the
remaining gaps are in engine internals (not composition policy), the owner may switch the engine
backend behind the `Method`/`DrakeySession` boundary without touching adapters.

**Consequences.**
- + Full control over composition, candidates, plugins, and licensing story.
- + Independent implementation is better for a "clean-room, no GPL" claim.
- − We inherit the orthography edge-case work (the most expensive correctness work).
- − Duplicate effort if the escape hatch is taken late.

**Revisit:** at the Phase 1 review, with measured agreement numbers.

---

## ADR-0006 — Methods are data; charset is a separate stage

**Status:** Accepted

**Context.** UniKey couples methods, encodings and the engine; adding a method means C++ changes.
The brief explicitly asks to separate input methods from encodings and to allow custom methods.

**Decision.** A closed condition vocabulary + rule files (TOML) define methods; a `Charset` stage maps
the internal structured text to output; composition policy is separate again.

**Consequences.**
- + New methods need no code; testable; auditable; no scripting language.
- − Some exotic method needs may exceed the condition vocabulary; extending it is a reviewed change.
- − Slight indirection cost per key (negligible; measured).

**Revisit if:** ≥ 3 requested methods cannot be expressed.

---

## ADR-0007 — Inline editing is the default UX; preedit is the fallback

**Status:** Accepted

**Context.** Vietnamese users expect no underline (UniKey behaves this way). Some apps/platforms
cannot support safe inline editing (missing surrounding text, secure fields, known-bad apps).

**Decision.** Default `inline_edit = "auto"`: inline when the adapter supports deletion and the app is
not denylisted; otherwise preedit. A surrounding-text mismatch **aborts** the token instead of deleting.

**Consequences.**
- + Familiar UX; no underline in the common case.
- − Requires reliable deletion semantics per platform (code-point counts).
- − Denylist maintenance; must be data, not code.

**Revisit if:** inline editing proves unsafe in a major app class.

---

## ADR-0008 — No bundled dictionary in MVP; rule-based syllable validation

**Status:** Accepted

**Context.** Dictionary data licensing is unresolved; MVP typing does not need a word list; syllable
phonotactics are sufficient to decide "is this Vietnamese?" for spell-check and English passthrough.

**Decision.** MVP ships zero dictionary data. `drakey-dict` exists behind a feature flag. Validation is
structural. Completion/prediction wait for Phase 4 and a licence decision (D5).

**Consequences.**
- + No licensing blocker for 1.0; smaller installers; faster startup.
- − No suggestions/candidates in MVP (acceptable: UniKey has none either).
- − Prediction becomes a later differentiator, not a launch feature.

**Revisit:** when a permissive word list is verified.

---

## ADR-0009 — Unicode-only live output in v1; legacy encodings as a converter

**Status:** Accepted

**Context.** Modern text APIs accept Unicode only (TSF UTF-16, D-Bus/UTF-8, Wayland UTF-8, NSString).
Legacy 1-byte encodings (TCVN3, VNI-Windows, VISCII…) are font hacks that cannot be delivered through
these APIs. **[F]**

**Decision.** Live output: NFC (default), NFD, VIQR/NCR/UTF-8-literal escapes. Legacy encodings ship as
a file/clipboard converter in a later phase, with explicit reporting of unmapped characters.

**Consequences.**
- + Honest platform matrix; no hooks; no broken copy/paste.
- − Users editing legacy-font documents must convert first (a workflow, not live typing).
- − A Windows-only live legacy mode remains a possible opt-in later.

**Revisit:** only with measured demand and a threat-model update.

---

## ADR-0010 — Plugins are sandboxed WASM (`wasmi`), after 1.0

**Status:** Accepted (design only)

**Context.** An extension model is a differentiator, but native plugins are an unacceptable security
and notarisation risk. JIT runtimes require executable memory (macOS hardened runtime). **[F]**

**Decision.** WASM interpreter with fuel metering, capability grants, no I/O imports, JSON ABI v1,
manual installation only.

**Consequences.**
- + Safe, deterministic, portable, auditable.
- − Interpreted performance limits plugin complexity (acceptable for token-level transforms).
- − More work than "load a .dll"; that is the point.

**Revisit:** never for native code; possibly for a richer declarative plugin format.

---

## ADR-0011 — Settings UI is one Rust codebase (`egui`), not a webview

**Status:** Proposed

**Context.** Settings are used rarely but must not compromise the product. Tauri adds a browser engine
and per-OS webview differences; GTK/Qt add heavy native dependencies; `egui` is MIT/Apache, `unsafe`-free
and cross-platform. **[F]**

**Decision.** `drakey-settings` uses `egui/eframe`, with OS-native tray integration via a small
platform-specific module. Candidate windows are **not** egui (they must integrate with the OS).

**Consequences.**
- + One UI codebase, no webview, no C dependencies, permissive licence.
- − Non-native look; accessibility is weaker than native toolkits.
- − egui releases break APIs; pin versions.

**Revisit if:** accessibility or polish becomes a product blocker (then per-OS native shells).

---

## ADR-0012 — One config format with explicit schema version and migration

**Status:** Accepted

**Context.** Multiple processes (Windows: one per app) read config; users upgrade and downgrade; a
corrupt config must never break typing.

**Decision.** TOML, `schema_version` integer, atomic writes, backup, pure migration chain, forward-
compatible reader (unknown keys ignored), newer-schema files read as defaults + warning.

**Consequences.**
- + Predictable upgrades, testable migrations, no hidden state.
- − Migration code must be maintained forever (small, pure functions).
- − Config is plain text (fine: no secrets).

**Revisit:** never; this is a one-way door we want.

## ADR-0013 — Narrow BSL-1.0 exceptions for settings dependencies

**Status:** Proposed — maintainer review required before distributing the settings application

**Context.** The separate `drakey-settings` workspace enables eframe's clipboard feature so users can
paste paths and test text. Its resolved graph includes `clipboard-win` 5.5.0 and `error-code` 3.4.0,
both reported by `cargo-deny` as BSL-1.0. The license is not in the global allowlist, so the settings
supply-chain job correctly failed instead of silently accepting either dependency.

**Decision.** Keep the clipboard feature for usability and propose BSL-1.0 only for `clipboard-win` 5.5.0
and `error-code` 3.4.0 through separate version-constrained `deny.toml` exceptions. Do not add BSL-1.0 to
the global allowlist. A version, license-expression, or dependency-graph change must fail the audit until
reviewed again. Before distributing a settings binary, a maintainer must approve or reject these exceptions
and ensure exact third-party license notices are included in the generated notices.

**Consequences.**
- + Users retain normal clipboard paste in the settings and preview fields; no license is accepted globally.
- + CI makes dependency upgrades visible by restricting the exceptions to exact crate versions.
- − The current pre-alpha CI policy includes proposed, not owner-approved, exceptions; this remains a release
  blocker until a maintainer reviews them.

**Revisit if:** either crate changes version or license, eframe changes clipboard implementation, the
`error-code` dependency path changes, or the settings app is prepared for distribution.

## ADR-0014 — Scoped font-license exception for settings preview

**Status:** Proposed — maintainer/license review required before distributing the settings application

**Context.** The settings workspace's Ubuntu `cargo-deny` audit rejects the `epaint_default_fonts` 0.38.1
package's declared composite license expression because `OFL-1.1` and `Ubuntu-font-1.0` are not in the
allowlist. This is an intentional fail-closed signal from the GUI dependency audit, not a core-engine
license issue. The package is pulled by eframe's default-font bundle.

**Decision.** Propose a package-and-version-scoped `deny.toml` exception for only
`epaint_default_fonts@0.38.1`, allowing only the two additional identifiers in that package's declared
expression. Do not add either license to the global allowlist. Any version or license-expression change
must fail CI and receive a fresh review. Before distributing the settings app, a maintainer must review the
actual bundled font/license notices, approve or reject this exception, and include required notices in the
release inventory. This ADR records a proposal; it is not legal advice or owner approval.

**Consequences.**
- + The settings dependency audit can stay strict without broadening accepted licenses for unrelated crates.
- + Font dependency updates remain visible and block until this exact exception is reviewed again.
- − This proposed exception, together with ADR-0013, is a release blocker until maintainer review and notice
  verification are complete.

**Revisit if:** the epaint default-font package changes version or its license expression, fonts are replaced,
or the settings app is prepared for distribution.
