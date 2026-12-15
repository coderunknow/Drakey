# 07 — Engine and composition specification

**Status:** Draft · **Date:** 2026-12-13 · **Scope:** `drakey-core` + `drakey-session`
**Normative language:** MUST / SHOULD / MAY (RFC 2119). Everything here is **[A]** design unless tagged
otherwise.

---

## 1. Purpose and boundaries

The engine turns a stream of `KeyEvent`s into a stream of `Effect`s for one input context. It:

- MUST be deterministic: same inputs + same config + same capabilities ⇒ same effects.
- MUST NOT perform I/O, read clocks, spawn threads, or panic on arbitrary input.
- MUST NOT know about Windows, Linux, macOS, or any UI toolkit.
- MUST be safe against hostile key sequences (fuzzing is a release gate).

The adapter is responsible for: obtaining keys, converting OS key codes, applying effects to the text
store, drawing UI, and reporting capabilities.

---

## 2. Input model

```rust
pub struct KeyEvent {
    pub seq: u64,
    pub code: KeyCode,
    pub ch: Option<char>,   // layout-resolved character, e.g. 'a', 'ư' on a Vietnamese layout
    pub mods: Modifiers,
    pub repeat: bool,
    pub kind: KeyKind,      // Down | Up
}
```

### 2.1 Key classification (in order)

1. `mods.ctrl || mods.alt || mods.meta` → **command key**: `PassThrough` (and commit any active token).
2. `code` is `Backspace` → **editing key** (§6).
3. `code` is `Escape` → **escape** (§7).
4. `code` in {`Enter`,`Tab`,`Left`,`Right`,`Up`,`Down`,`Home`,`End`,`Delete`,`PageUp`,`PageDown`}
   → **boundary key**: commit token, then `PassThrough`.
5. `code` is `Space` → **boundary + insert space**.
6. `code` is `Other(_)` → `PassThrough`.
7. `ch` is `Some(c)` where `c` is a printable character → **text key** (§4).
8. otherwise → `PassThrough`.

Modifier keys themselves (Shift, Ctrl, …) arrive as `kind: Up/Down` with `Other`; they are ignored.

### 2.2 Physical vs character keys

The engine consumes **characters**, not scan codes. Rationale: Telex `s` must mean the letter `s` on
AZERTY, QWERTZ, Vietnamese layouts, and IME-composed input alike. Adapters MUST resolve the layout
character before calling the engine. Caps Lock is applied by the adapter (or reported in `mods.caps`
when the platform cannot apply it); the engine handles upper/lower casing itself (§8).

---

## 3. Token state machine

```rust
struct Token {
    raw: SmallVec<[char; 32]>,  // printable keys the user typed for this token
    output: SmolStr,            // last text we emitted (committed or preedit)
    mode: Mode,                 // Inline | Preedit
    valid: bool,                // still a plausible Vietnamese syllable
    consumed: bool,             // at least one key was an IME modifier
    start_seq: u64,
}
```

States: `Idle → Composing → (Committed | Restored | Abandoned) → Idle`.

| Transition | Trigger | Effects |
|---|---|---|
| Idle → Composing | first text key that begins a Vietnamese syllable | insert literal letter (inline) or preedit |
| Composing → Composing | text key / tone key / shape key | `ReplaceBefore` diff or preedit update |
| Composing → Idle | boundary key | commit (already inline) + pass boundary |
| Composing → Idle | Escape | `Restore { raw }` (default) |
| Composing → Idle | focus loss / app switch / reset | commit current output |
| Composing → Idle | backspace until empty | nothing left to edit; pass through |
| Composing → Abandoned | surrounding text mismatch | no deletion, drop token, pass through |
| Idle → Idle | any non-text key | `PassThrough` |

**Invariant:** at most one active token per input context.

---

## 4. Text key handling

```
on_text(c):
  if !token.active:
      start_token()
  token.raw.push(c)
  candidate = method.apply(token.raw, config)          // §5, 08
  if candidate.is_none():                              // method does not consume this key
      token.valid = false
      emit_literal(c)                                  // inline insert or preedit append
      maybe_end_token_if_hopeless()
      return
  if candidate.is_some() && validate(candidate):       // §9
      new_output = candidate.text
  else:
      new_output = literal_rendering(token.raw)        // typed keys, no Vietnamese conversion
      token.valid = false
  emit_diff(token.output, new_output)                  // §10
```

### 4.1 "Consumed" vs "literal"

A method **consumes** a key when it contributed to a diacritic/shape/tone change (`s` after `toan`
producing `toán`, `w` after `u` producing `ư`). Otherwise the key is inserted literally. This
distinction drives repeat-to-cancel (§7.2) and English passthrough.

### 4.2 English passthrough ("collision recovery")

When the raw sequence cannot be a Vietnamese syllable (per §9), the token becomes `valid = false` and
all subsequent characters are appended literally until a boundary. Examples:

| Keys | Output |
|---|---|
| `facebook` | `facebook` |
| `password` | `password` |
| `as` | `á` |
| `ass` | `as` (repeat-to-cancel) |
| `affter` (typo) | depends on `auto_restore`; default keeps `affter` if it is not a valid syllable |

**Spell-check mode (`spell_check = true`, default)** gates this: conversions only happen while the
partial output is a plausible Vietnamese syllable. With `spell_check = false`, conversion is greedy
(UniKey-like "type anything") and English words get mangled — this is a documented trade-off, not a bug.

---

## 5. Method interface (details in 08)

```rust
pub trait Method {
    fn id(&self) -> MethodId;
    fn apply(&self, raw: &[char], cfg: &MethodConfig) -> Option<Apply>;
    fn restore(&self, raw: &[char]) -> SmolStr;   // literal keys → text
}

pub struct Apply {
    pub text: SmolStr,          // full replacement for the token
    pub consumed: bool,
    pub tone_applied: Option<Tone>,
    pub shape_applied: Option<Shape>,
}
```

`apply` is a pure function of the raw key sequence. Recomputing the whole token on every key (≤ 32
chars) is fast and eliminates incremental-state bugs; the O(1) backspace requirement is met with a
snapshot stack (§6.3).

---

## 6. Backspace

### 6.1 With an active token

```
on_backspace():
  if token.raw.is_empty(): pass_through()
  else:
      token.raw.pop()
      if token.raw.is_empty(): restore_to_empty_and_end()
      else: emit_diff(token.output, method.apply(token.raw))
```

The observed UniKey behaviour for `as` → `á` then Backspace is **not documented**; it is recorded as
**[?]** and pinned by a transcript test in Phase 1 (see [15](15-test-benchmark.md) §4). Both candidate
policies are implemented behind a config switch until the recording decides the default:

- `backspace = "pop_key"`: `as` → `á` → backspace → `a`.
- `backspace = "remove_accent"`: `as` → `á` → backspace → `as` (accent removed, keys kept).

### 6.2 With no active token

`PassThrough` — the app deletes its own character. The engine MUST NOT try to "repair" text it does not
own.

### 6.3 Complexity

Raw keys ≤ 32; recompute is O(n) with n ≤ 32 and no heap allocation (fixed buffer). A snapshot stack of
8-byte-packed states gives O(1) restore for the common single-key undo. Benchmarked in [15](15-test-benchmark.md).

---

## 7. Escape, repeat-to-cancel, restore

### 7.1 Escape

Default `escape = "restore"`: replace the token with the literal raw keys (`vieejt` → `vieejt`) and end
the token. Alternative `escape = "passthrough"` sends Escape to the app after committing.

### 7.2 Repeat-to-cancel

Pressing the same modifier key twice on the same token cancels its effect and emits the key literally:

| Keys | Result |
|---|---|
| `as` | `á` |
| `ass` | `as` |
| `aww` | `aw` |
| `ddd` | `dd` |

This behaviour is user-visible in every Vietnamese IME; it MUST be tested. Exact semantics for shape
keys on different bases (`ôô`, `ưư`) are pinned by the corpus.

### 7.3 Restore-original

A hotkey (`Ctrl+Shift+Z` default) restores the last committed token to its raw keys, using
`ReplaceBefore` over the *known* output length. If the adapter cannot verify the text at the caret, the
operation MUST be refused (no blind deletion).

---

## 8. Case handling

| Input | Output |
|---|---|
| `dd` | `đ` |
| `Dd`, `dD` | `Đ` |
| `DD` | `Đ` |
| `DDD` | `DD` (repeat-to-cancel) |
| `toans` | `toán` |
| `TOANS` | `TOÁN` |
| `Toans` | `Toán` |
| `tOans` | `tOán` (per position) |
| mixed internal caps (`tOAnS`) | `tOÁn` (per position; never invent case) |

Rules:

1. The **case of the base letter** determines the case of the composed letter (`đ`, `Đ`, `ư`, `Ư`).
2. The case lives on the **letter**, not on the word: every letter keeps the case it was typed in.
   The word is never re-cased as a whole, so no capital is invented (`tOans` is `tOán`, not `Toán`)
   and none is silently dropped (`bS` is `bS`, not `bs`).
3. Tone/shape marks carry no case of their own.
4. The **stroke** is the only rule that creates a letter (`d` → `đ`); its case is the case of the
   base letter *or* of the key that created it, whichever is uppercase (`dD` is `Đ`).
5. A **modifier** never changes the case of the letter it modifies (`aS` is `á`, not `Á`).
6. Caps Lock is applied by the adapter before the engine sees `ch`; if the adapter cannot, it sets
   `mods.caps` and the engine uppercases.

> **Resolution (2026-12-13).** The first draft of this table contradicted itself: it required
> `tOans` → `Toán` (first-letter capitalisation wins) *and* `tOAnS` → follow the base letters' case
> per position. The implemented model is the second one, because "never invent case" is the only
> rule that never rewrites a letter the user typed. The mixed-case row was therefore wrong, not the
> implementation. No UniKey transcript covers mixed-case words yet, so the row stays provisional in
> [22 §3](22-implementation-status.md).

---

## 9. Vietnamese syllable validation

Validation decides (a) whether a partial sequence may still become Vietnamese, and (b) whether a
completed token is plausible. It is **structural** (phonotactics), not dictionary-based, in MVP.

Model:

```rust
struct Syllable {
    onset: Onset,      // "", b, c, ch, d, đ, g, gh, gi, h, k, kh, l, m, n, ng, ngh, nh, p, ph, q(u), r, s, t, th, tr, v, x
    medial: Medial,    // none | w  (o/u in oa, oe, uy, qu-, gi-)
    nucleus: Nucleus,  // a ă â e ê i o ô ơ u ư y and diphthongs/triphthongs
    coda: Coda,        // "", c, ch, m, n, ng, nh, p, t (+ semivowels o, u, i)
    tone: Tone,        // ngang, huyền, sắc, hỏi, ngã, nặng
}
```

Rules (summary; full table in `data/` and tests):

- Valid onsets/codas per standard Vietnamese phonology; `gi` and `qu` are onsets (§9.1).
- Rime inventory limited to attested combinations (`oa`, `oe`, `uy`, `iê`, `yê`, `uô`, `ươ`, `ia`,
  `ua`, `ưa`, …). Unknown rimes ⇒ not Vietnamese.
- `c/k/q`, `g/gh`, `ng/ngh` distribution rules enforced for *suggestions*, not for rejection (users
  type `cute`, `google`). Validation MUST be permissive enough not to block legitimate loanwords.

### 9.1 Tone placement (both styles)

Input: nucleus cluster + coda + `tone_style`.

```
if nucleus contains a vowel with a quality mark (â ê ô ơ ư ă):
    place on that vowel; for ươ place on ơ
elif nucleus is a single vowel:
    place on it
elif coda is non-empty:
    place on the last vowel of the nucleus
elif nucleus is a triphthong:
    place on the middle vowel
else:  # two vowels, no coda
    if rime in {oa, oe, uy}:
        tone_style == old  -> first vowel
        tone_style == new  -> second vowel
    else:
        place on the first vowel
```

Verified against the standard descriptions of the "old" and "new" styles, which differ **only** in
`oa`, `oe`, `uy` without a coda (`hòa/hoà`, `khỏe/khoẻ`, `thủy/thuỷ`). **[F]**

`gi` and `qu`: treat `gi`+vowel and `q`+`u` as onsets, so `già`, `quà` place the tone on `a`. **[F]**

---

## 10. Diffing and effects

```
emit_diff(old: &str, new: &str):
  common = longest_common_prefix(old, new)   // grapheme-cluster granularity
  del = old[common..]                        // in code points
  ins = new[common..]
  if del.is_empty(): Insert { ins }
  else: ReplaceBefore { delete: CodePoints(del.count), text: ins }
```

**Implemented (2026-12-13):** `Engine::emit` keeps the common prefix of the previous and new rendering
and returns only the remainder, so a keystroke that only adds a letter emits `Insert` (delete 0). Covered
by the transcript tests and the JSONL replay (`crates/drakey-core/tests/data/telex.jsonl`).

**Implemented (2026-12-14):** the common prefix is found at grapheme-cluster granularity
(`drakey_core::unicode::common_prefix_clusters`), so a replacement never splits a letter: the base and
the marks that belong to it are one unit. The count that comes out is still in code points, so the
invariant below holds in one place: **the host always deletes code points, and the session, the C ABI
and the engine all count the same way.**

Rules:

1. Deletion counts are in **code points**, because that is what text stores delete. Grapheme-cluster
   granularity is used only to find the prefix. A precomposed `ế` is 1 code point; NFD is 3.
2. The engine MUST NOT delete more code points than it previously inserted for this token.
3. `MAX_REPLACE_UNITS = 32` code points; exceeding it is an internal error (`ERR_STATE`), not a bigger
   delete.
4. If `capabilities.delete_before == false`, inline mode is unavailable: switch to preedit (§11).

---

## 11. Inline vs preedit modes

| Mode | When | How | Risks |
|---|---|---|---|
| **Inline** (default) | adapter supports delete-before and we own the text | commit characters, replace suffix on each key | app may transform text (autocorrect, IME-in-IME), so verify `surrounding_text` when available |
| **Preedit** | no delete support, candidates visible, secure field, unknown app | `Preedit`/`CommitPreedit` effects | underline visible (UX regression), app-specific preedit quirks |

Selection policy (`inline_edit` config):

- `always`: inline; if the adapter cannot, refuse to compose (pass through) and warn.
- `auto` (default): inline if capabilities allow **and** the app is not on the preedit denylist.
- `never`: always preedit.

The denylist is data (`data/apps/preedit.toml`), user-overridable, never hard-coded per app name in
business logic.

**Safety check:** before a `ReplaceBefore`, if `surrounding_text` is available and does not end with
`token.output`, the engine MUST abandon the token (`ERR_STATE`) and pass keys through. This single rule
prevents the catastrophic "IME deleted my paragraph" class of bugs.

---

## 12. Candidates and suggestions (interface reserved for later)

MVP ships no candidate UI, but the engine API reserves it:

```rust
pub struct CandidateSet { pub items: SmallVec<[Candidate; 9]>, pub selected: u8 }
pub struct Candidate { pub text: SmolStr, pub kind: CandidateKind, pub score: u16 }
```

Rules for later phases: candidates never change the committed text by themselves; selecting a
candidate is an explicit user action; candidate text is generated locally only.

---

## 13. Session API (what adapters call)

```rust
impl Session {
    fn key(&mut self, ev: KeyEvent) -> Outcome;   // ≤ 1 ms budget
    fn event(&mut self, ev: SessionEvent) -> Outcome;
    fn set_capabilities(&mut self, caps: Capabilities);
    fn set_profile(&mut self, profile: &Profile);
    fn snapshot(&self) -> SessionState;          // for diagnostics/tests
}

pub enum SessionEvent { FocusIn { app: AppId }, FocusOut, Reset, SecureInput(bool),
                        SurroundingText(Option<SurroundingText>), AppTextChanged }
```

Outcome:

```rust
pub struct Outcome { pub consumed: bool, pub effects: SmallVec<[Effect; 4]>, pub status: Status }
```

`consumed = false` means the adapter must pass the original key to the app (the engine may still have
emitted effects, e.g. committing a previous token).

---

## 14. Hotkeys

| Hotkey | Default | Behaviour |
|---|---|---|
| Toggle Vietnamese/English | `Ctrl+Shift` (configurable) | Pass through; switch mode; commit token |
| Restore last word | `Ctrl+Shift+Z` | Restore raw keys of the last token |
| Emoji picker (later) | `Ctrl+Shift+E` | Opens panel; no text sent anywhere |
| Convert selection (later) | `Ctrl+Shift+C` | Opens converter with the selection only if the user invoked it |

Hotkey handling is the adapter's job when the platform owns hotkeys (TSF: language profile switch;
macOS: input source switch). The engine only handles keys it receives.

---

## 15. Configuration consumed by the engine

```toml
schema_version = 1

[engine]
method = "telex"
tone_style = "old"          # old | new
spell_check = true
auto_restore = true
inline_edit = "auto"        # auto | always | never
escape = "restore"          # restore | passthrough
backspace = "pop_key"       # pop_key | remove_accent   (fixed by Phase 1 recording)
max_token_chars = 32
modern_onsets = false       # f, j, w as onsets (bamboo-core-compatible option)

[macros]
enabled = false
file = "macros.tsv"         # loaded lazily, local only

[profiles]
# see 05 §10
```

Validation rules: unknown keys are warnings (forward compatibility), invalid values are errors that
fall back to the default for that field. `schema_version` newer than supported ⇒ read-only defaults.

---

## 16. Determinism and testability requirements

- Every effect stream is reproducible from `(config, capabilities, key transcript)`.
- The engine exposes a `replay` API used by `drakey-cli` and the golden tests.
- No `HashMap` iteration order may influence output (use sorted/`BTreeMap` or index-based structures).
- Time, locale, and environment must not affect output; the adapter supplies anything environmental.

---

## 17. Error and edge cases (must be tested)

| Case | Expected |
|---|---|
| Empty token + Backspace | pass through |
| 33+ character token | commit at `max_token_chars`, start a new token, never lose keys |
| Surrogate/emoji input | pass through; never inside a token |
| Composition of 1000 random keys | no panic, bounded memory, monotonic effects |
| App clears text under us | `ERR_STATE`, no deletions |
| Focus loss mid-token | commit output, reset |
| Secure field | no composition, no learning, pass through |
| Changing method mid-token | commit under old method, start fresh (documented) |
| Changing `tone_style` mid-token | recompute token (deterministic) or commit first — choose recompute, test it |
| Repeat key at token start (`ss`) | `ss` (literal), not `s` |
| IME-in-IME (OS IME also active) | detected in diagnostics, not "fixed" silently |
