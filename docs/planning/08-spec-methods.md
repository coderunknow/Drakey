# 08 — Input method specification (Telex, Simple Telex, VNI, VIQR, custom)

**Status:** Draft · **Date:** 2026-12-13 · **Scope:** `drakey-methods`, `data/methods/*.toml`
**Principle (ADR-0006):** a method is **data**, interpreted by one engine. Adding a method must not
require a code change or a rebuild.

---

## 1. What a method is (and is not)

A method maps **raw key characters** to **Vietnamese letter/tone changes** over a token. It is *not*:

- an encoding (see [09](09-spec-charset.md)),
- a keyboard layout (the adapter resolves the layout character first),
- a composition policy (that is [07](07-spec-engine.md)).

Consequence: the same method can output Unicode, NFD, or (later) a legacy encoding, and the same
encoding can be produced by any method. This separation is the product thesis.

---

## 2. Reference behaviour

| Method | Tone keys | Shape keys | `đ` | Remove tone | Notes |
|---|---|---|---|---|---|
| **Telex** | `s`=sắc, `f`=huyền, `r`=hỏi, `x`=ngã, `j`=nặng | `aa`=â, `ee`=ê, `oo`=ô, `aw`=ă, `ow`=ơ, `uw`=ư, `w`=ư standalone, `[`=ơ, `]`=ư | `dd` | `z` (tone **and** shapes) | Default method. **[F]** |
| **Simple Telex** | same | same **except**: a leading `w` stays `w` (W only converts after U/O/A), and `[`/`]` are not special | `dd` | `z` | UniKey 4.6 RC2 behaviour. **[F]** |
| **VNI** | `1`..`5` (sắc, huyền, hỏi, ngã, nặng) | `6`=â/ê/ô, `7`=ơ/ư, `8`=ă | `9` after `d` | `0` | Familiar to VNI typists; digits must not leak when used as modifiers. **[F]** |
| **VIQR** | `'`=sắc, `` ` ``=huyền, `?`=hỏi, `~`=ngã, `.`=nặng | `^`=â/ê/ô, `+`=ơ/ư, `(`=ă | `dd` | `0` | Escape char `\`. `VIQR*` variant uses `*` for horn. **[F]** |
| **Microsoft / Windows layout** | n/a (layout produces precomposed letters) | n/a | n/a | n/a | Supported implicitly: the adapter delivers `ư` etc. as `ch`; the engine treats them as literals. |

> **Source note.** The Simple Telex rule (leading `W` not converted; only after U/O/A; no `[`/`]`
> handling) comes from UniKey's official 4.6 RC2 release notes **[F]**. The Telex/VNI/VIQR key tables
> above are widely published but are recorded here from secondary documentation **[F-2]**; every row is
> confirmed against UniKey transcripts in Phase 1 (see [15 §4](15-test-benchmark.md)) before it becomes
> normative.

The "old vs new" tone-placement style is **not** a method; it is an engine setting that affects every
method ([07 §9.1](07-spec-engine.md)).

---

## 3. Method file format (schema v1)

**Implementation note (2026-12-13).** The rule kinds below are implemented as `drakey_core::spec::Rule`
(`Tone`, `Shape`, `HornPair`, `Stroke`, `Double`, `Clear`, `Untone`, `Insert`, `Append`) and the four
built-in methods are `MethodSpec` constants interpreted by `spec::interpret`. Evaluation is ordered -
first applicable rule wins - which is how Telex `w` falls back from `ươ` to `ă`/`ơ`/`ư` to a literal.
The TOML reader maps this schema onto those variants; the engine needs no further change.

**Implementation note (2026-12-13, later).** `crates/drakey-methods` now reads this schema:
`drakey_methods::load` turns a file into a `MethodSpec` that the engine runs unchanged. The reader is
part of the crate (no `toml` dependency), the file format is checked strictly, and the four built-in
methods ship as data in `data/methods/*.toml`; a test proves that every file describes its built-in
method exactly and types every transcript row the same way.

What the loader supports today:

| Schema part | State |
|---|---|
| `schema`, `id`, `name`, `description`, `language`, `escape_char`, `override` | Implemented |
| `repeat_cancels` | Accepted, but only `true`: the engine always cancels a repeated modifier |
| `[[rule]]` with `key`, `kind`, `priority` | Implemented |
| `tone`, `shape` (incl. `auto`), `text`, `when` | Implemented |
| `when = { has_vowel, no_letters, tone_present, position, last_vowel_in }` | Implemented, and only these |
| `when` with `tone_absent`, `shape_absent_for`, `preceded_by`, `rime_in`, `all`/`any`/`not` | **Not** implemented: a file that uses them is rejected with a message, never half-read |
| Rule kinds beyond §3.1 (`literal`, macros) | Not implemented |

A file is rejected when a field is unknown, when a condition is not supported for its rule kind, when
two rules for the same key have the same priority, or when the id collides with a built-in method
without `override = true`. A rule that cannot fire is a warning, not an error.

```toml
schema = 1
id = "telex"
name = "Telex"
language = "vi"
description = "Vietnamese Telex (UniKey-compatible)"

# Optional: characters that escape the next key (VIQR uses "\")
escape_char = "\\"

# Repeat-to-cancel: pressing the same modifier twice emits it literally
repeat_cancels = true

# Ordering matters when two rules match the same key.
# Each rule is evaluated against the current token (raw keys + derived letters).
[[rule]]
key = "s"
kind = "tone"
tone = "acute"
when = { has_vowel = true, tone_absent = true }
priority = 100

[[rule]]
key = "w"
kind = "shape"
shape = "auto"            # resolves from the last vowel: a→ă, o→ơ, u→ư
when = { has_vowel = true, shape_absent_for = "auto" }
priority = 90

[[rule]]
key = "w"
kind = "insert"
text = "ư"                # standalone w at token start
when = { position = "start", no_letters = true }
priority = 10

[[rule]]
key = "z"
kind = "remove_tone"
when = { tone_present = true }
priority = 100
```

### 3.1 Rule fields

| Field | Values | Meaning |
|---|---|---|
| `key` | one character | Trigger key, compared after layout resolution and case folding (case is remembered) |
| `kind` | `tone`, `shape`, `insert`, `append`, `stroke`, `horn_pair`, `double`, `remove_tone`, `remove_all` | What happens. The escape key of a method is its `escape_char`, not a kind |
| `tone` | `acute`,`grave`,`hook`,`tilde`,`dot` | For `kind = "tone"` |
| `shape` | `circumflex`,`breve`,`horn`,`auto` | Target vowel shape; `auto` picks per base vowel |
| `text` | string | For `kind = "insert"` |
| `when` | condition object | Guard (see §3.2) |
| `priority` | integer | Higher wins. Two rules for one key with equal priority are a **schema error** only when neither has a `when` (§3.4) |

### 3.2 Condition expressions (closed set, no scripting)

| Condition | Semantics |
|---|---|
| `has_vowel` | token contains at least one Vietnamese vowel letter |
| `no_letters` | token has no letters yet |
| `position` = `start`/`end`/`any` | relative to the token |
| `tone_absent` / `tone_present` | tone state of the token |
| `shape_absent_for` | the target vowel does not already carry the shape |
| `last_vowel_in = ["a","o","u",…]` | constrains which vowel a modifier applies to |
| `rime_in = ["uo","uoi",…]` | constrains the rime (advanced methods) |
| `preceded_by = ["d"]` | for `đ` (VNI `9`, Telex `dd`) |
| `all = [ … ]`, `any = [ … ]`, `not = { … }` | boolean composition (depth ≤ 4) |

`last_vowel_in` is accepted on `shape` and `double` rules only, and `shape_absent_for` on `shape` rules
only; the loader refuses any other use. The conditions of one `when` table all have to hold.

Anything expressible only with a script is **out of scope** for method files; that is what plugins are
for (post-1.0). This keeps method files auditable and deterministic.

### 3.3 `shape = "auto"` resolution

| Last/base vowel | Result |
|---|---|
| `a` | `ă` (breve) |
| `o` | `ơ` (horn) |
| `u` | `ư` (horn) |
| `e` | `ê` (circumflex) — only if the method declares it (Telex does **not**; `ee` does) |
| none | `insert.text` rule (Telex: `ư`) |

Telex's `ee`, `oo`, `aa` are separate `kind = "shape"` rules with `key` equal to the vowel and
`when = { last_vowel_in = ["e"] }` etc., so `auto` is not overloaded.

### 3.4 Conflict detection (build-time and load-time)

The loader rejects a method file when:

1. two rules have the same `key` and the same `priority` and overlapping `when` (conservatively:
   both lack `when`),
2. a `shape`/`tone` rule can never fire (dead rule) — warning,
3. `id` collides with a built-in (user override requires `override = true`),
4. conditions nest deeper than 4, or reference unknown fields,
5. `text` is longer than 8 characters (modifiers are not macros).

Rule 1 is the rule that applies; §3.2 says the same in short. A method file of a newer schema version is
refused: a method has no meaningful default. The configuration file is the one that reads a newer schema
with defaults and a warning ([ADR-0012](12-adrs.md)).

User-authored methods live in `<config_dir>/methods/*.toml`, are validated with the same loader, and
never execute code.

---

## 4. Worked examples (conformance cases)

All must appear in `tests/transcripts/` with expected output. Tone style `old` unless stated.

| Method | Keys | Output | Why |
|---|---|---|---|
| Telex | `vieejt` | `việt` | `ee`→ê, `j`→nặng |
| Telex | `toans` | `toán` | tone at end |
| Telex | `truowngf` | `trường` | `uw`→ư, `ow`→ơ, `f`→huyền |
| Telex | `ddi` | `đi` | `dd`→đ |
| Telex | `aw` | `ă` | breve |
| Telex | `w` | `ư` | standalone |
| Telex | `[` | `ơ` | bracket shortcut |
| Telex | `]` | `ư` | bracket shortcut |
| Telex | `as` `s` | `as` | repeat-to-cancel |
| Telex | `z` after `á` | `a` | remove tone |
| Simple Telex | `w` | `w` | leading W not converted |
| Simple Telex | `uw` | `ư` | W after U converts |
| Simple Telex | `[` | `[` | brackets literal |
| VNI | `vie6t5` | `việt` | 6→ê, 5→nặng |
| VNI | `d9i` | `đi` | 9→đ |
| VNI | `du7o7ng2` | `dường`? | `u7`→ư, `o7`→ơ, `2`→huyền |
| VNI | `a1` | `á` | 1→sắc |
| VNI | `a0` | `a` | 0 removes tone |
| VIQR | `vie^.t.` | `việt` | `^` + `.` |
| VIQR | `ddu+o+`ng` | `đường` | `dd`, `+` |
| VIQR | `a\?` | `a?` | escape |
| Microsoft layout | `ư` (from layout) | `ư` | adapter supplies `ch` |

> The VNI `du7o7ng2` row is a **specification target**, not a verified UniKey transcript. It must be
> checked against the Phase 1 recording and corrected if UniKey differs.

---

## 5. Method semantics that are easy to get wrong

1. **Modifier applies to the *syllable*, not the last character typed.** `toan` + `s` must find the
   nucleus `oa` and place the tone per §9.1 of [07](07-spec-engine.md), not on `n`.
2. **Shape changes can change the rime.** `uow` → `ươ`, but after `th`/`kh`/`qu` the same keys give
   `uơ` in some engines. This is orthographic nuance; encode it as an explicit `rime_in` rule and pin
   it with tests (bamboo-core documents the same distinction). **[F]**
3. **Digits are ambiguous in VNI.** `a1` is a tone; `2024` must stay `2024`. Rule: a digit acts as a
   modifier only when the token already contains a vowel and the digit's rule `when` matches;
   otherwise it is literal and ends the token.
4. **Case preservation.** Modifiers never change case; composed letters follow the base letter's case
   ([07 §8](07-spec-engine.md)).
5. **Escape.** VIQR's `\` suppresses the next key's modifier role for that token only.
6. **Repeat-to-cancel** must work for tone keys and shape keys, including the bracket shortcuts in Telex.

---

## 6. Adding a method (the extensibility test)

A new method must be shippable by:

1. writing one TOML file,
2. adding ≥ 10 conformance cases,
3. running `drakey-cli method check <file>` (schema + dead rules + conflicts),
4. adding the file to `data/methods/` and the settings UI list (data-driven, no code).

If a required behaviour cannot be expressed with the condition set, the correct response is to extend
the **condition vocabulary** (with tests) — not to add a scripting language to method files.

---

## 7. Method registry and identity

- `MethodId` is the stable `id` string (`telex`, `simple_telex`, `vni`, `viqr`, `viqr_star`, `custom:<id>`).
- IDs are part of the config and must never be renamed; display names are localized separately.
- A method declares the Vietnamese characters it can produce; the charset stage handles the rest.

---

## 8. Verification requirements

| Test | Gate |
|---|---|
| Every row in §4 as a golden transcript | Phase 1 exit |
| Property: applying a method twice to the same raw sequence is idempotent | Phase 1 |
| Property: no rule can produce an output longer than `max_token_chars * 3` code points | Phase 1 |
| Fuzz: random keys, random methods, no panic, bounded output | Phase 1 |
| Differential vs recorded UniKey transcripts (per method, ≥ 200 cases) | Phase 1 |
| Dead-rule/conflict lint on all shipped methods | CI |
| Custom method load from user dir, invalid files rejected with a message | Phase 2 (the loader and the rejection are done; the user directory is not) |
