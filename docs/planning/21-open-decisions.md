# 21 — Open decisions (human input required)

**Status:** Open · **Date:** 2026-12-13
Each decision blocks specific work. Recommendation is given; the owner decides and records the answer
here (date + initials). Nothing in Phase 1 starts until D1–D7 are closed.

---

## D1 — Engine strategy: own core vs adopt `bamboo-core`

**Blocks:** Phase 1 (PRs 3–8).
**Options:**
A. Own core, `bamboo-core` as test oracle only. Full control, more orthography work, clean-room story.
B. Depend on `bamboo-core` (MIT) as the engine backend; we build composition/candidates/adapters.
C. Fork `bamboo-core` into our workspace and evolve it.

**Recommendation:** **A**, with ADR-0005's measurable escape hatch (if Phase 1 agreement < 99.5 % on the
recorded corpus and the gaps are internal, switch to B).
**Why:** extensibility is the top priority; bamboo-core does not model candidates/plugins/learning;
bus factor 1; but its orthography work is real and should not be duplicated blindly.
**Impact if deferred:** cannot start core implementation; everything else can proceed.

---

## D2 — 1.0 platform scope

**Blocks:** Phase ordering, packaging budget.
**Options:**
A. Windows GA at 1.0; Linux and macOS beta (still shipped).
B. All three GA at 1.0 (adds ~3–4 months of native work).
C. Windows only until 2.0.

**Recommendation:** **A** — ship all three, but be honest in the release notes that Linux/macOS are beta
until their soak/matrix criteria pass. It keeps the cross-platform promise without lying.
**Impact if deferred:** roadmap cannot be scheduled beyond Phase 2.

---

## D3 — Minimum supported OS versions

**Recommendation:**
- Windows 10 1809+ and Windows 11 (x86, x64, ARM64).
- macOS 13 Ventura+.
- Ubuntu 22.04+, Fedora (current −1), Arch rolling; glibc baseline from Ubuntu 22.04.

**Why:** matches vendor support windows and what the frameworks require; avoids building for dead OSes.
**Impact if deferred:** CI images and packaging targets unspecified.

---

## D4 — Default tone-placement style

**Options:** old (`hòa`, `khỏe`, `thủy`) vs new (`hoà`, `khoẻ`, `thuỷ`).
**Context:** both are correct; Vietnamese school textbooks use the new style, UniKey defaults to old.
**[F]**
**Recommendation:** default **old** (matches the incumbent users are switching from), expose the setting
prominently, and mention it in onboarding. Revisit after beta feedback.
**Impact if deferred:** default config and corpus expectations unclear.

---

## D5 — Dictionary / word-list data licence

**Blocks:** F-40/41/42/43/44 (completion, learning, prediction, correction).
**Options:** permissive word list; our own corpus-derived list; user-provided only.
**Recommendation:** ship MVP without dictionaries (ADR-0008); start a licence audit now and do not embed
any list until its terms are verified (CC-BY-SA is a trap for derived data).
**Impact if deferred:** post-1.0 features slip; MVP unaffected.

---

## D6 — Code-signing and distribution budget

**Needs:** Apple Developer Program (~US$99/yr **[?]**), Windows OV/EV certificate (quote), domain/hosting.
**Recommendation:** approve Apple + OV certificate before the first public beta; EV only if SmartScreen
reputation becomes a measurable blocker.
**Impact if deferred:** unsigned builds, SmartScreen warnings, macOS Gatekeeper friction.

---

## D7 — Linux frontend scope

**Options:** IBus only (GNOME), Fcitx 5 only (KDE), both (recommended).
**Recommendation:** **both**, sharing one core; IBus first (GNOME is the default desktop), Fcitx 5 next.
**Impact if deferred:** Phase 3 scope and packaging list unknown.

---

## D8 — Settings UI toolkit

**Recommendation:** `egui` (MIT/Apache, no webview, `unsafe`-free), with a small native tray module.
**Alternative:** per-OS native settings (better polish, three codebases).
**Impact if deferred:** settings work cannot start; no effect on engine.

---

## D9 — Backspace policy default

**Blocked by:** recording Q1 ([15 §4](15-test-benchmark.md)).
**Options:** `pop_key` (remove the key) vs `remove_accent` (keep the keys).
**Recommendation:** match UniKey exactly once recorded; until then keep both and default to `pop_key`.
**Impact if deferred:** shippable with a setting, but parity claims are impossible.

---

## D10 — Identity and stable identifiers

**Needed:** bundle IDs (`org.drakey.Drakey`, `.inputmethod.` in the macOS id), Windows CLSIDs and profile
GUIDs, Linux app ID (`org.drakey.Drakey`), update-manifest domain, copyright holder in `LICENSE`.
**Recommendation:** register the domain/org now (they are permanent), generate CLSIDs once and never
change them; keep the MIT copyright line as-is unless the owner wants a different name.
**Impact if deferred:** blocks Phase 1 Windows registration and Phase 4 packaging.

---

## D11 — Legacy encodings scope

**Options:** converter only (recommended, ADR-0009); Windows live TCVN3 via injection (rejected for v1);
no legacy support at all.
**Recommendation:** converter in Phase 5/6; revisit live only with measured demand.
**Impact if deferred:** only affects post-1.0 scope.

---

## D12 — Crash reporting / telemetry

**Options:** none (recommended for 1.0); opt-in, text-free crash reports later.
**Recommendation:** **none** in 1.0. If added later: explicit opt-in, no keystrokes, no text, no IDs,
visible payload preview before sending.
**Impact if deferred:** none; default is "none".

---

## D13 — Documentation licence

**Recommendation:** MIT for docs and code (simplest, consistent with the repo). Alternative: CC BY 4.0
for prose. Decide before accepting external doc contributions.

---

## D14 — Support model

**Options:** community-only (issues/Discussions); paid support; sponsorship.
**Recommendation:** community-only until 1.0; decide monetisation only if it can preserve the privacy
promise (no data-based business model).

---

## Decision log

| ID | Decision | Date | By | Notes |
|---|---|---|---|---|
| D1 | | | | |
| D2 | | | | |
| D3 | | | | |
| D4 | | | | |
| D5 | | | | |
| D6 | | | | |
| D7 | | | | |
| D8 | | | | |
| D9 | | | | |
| D10 | | | | |
| D11 | | | | |
| D12 | | | | |
| D13 | | | | |
| D14 | | | | |
