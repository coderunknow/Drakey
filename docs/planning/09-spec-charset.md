# 09 — Charset, Unicode and legacy encoding specification

**Status:** Draft · **Date:** 2026-12-13 · **Scope:** `drakey-charset`, converter CLI
**Decision:** input methods and encodings are independent stages (ADR-0006). Unicode-only live output in
v1; legacy encodings ship as a converter (ADR-0009).

---

## 1. Internal text model

The engine never stores "bytes" or "code points with a tone baked in". It stores a small structured
value per Vietnamese letter:

```rust
pub struct VietText(pub SmallVec<[VietChar; 32]>);

pub enum VietChar {
    Plain(char),                       // a, b, 1, space, emoji, anything non-Vietnamese
    Vietnamese { base: Base, case: Case, shape: Shape, tone: Tone },
}

pub enum Base { A, E, I, O, U, Y, D }   // the 7 letters that can carry marks
pub enum Shape { None, Circumflex, Breve, Horn }  // â, ă, ơ/ư
pub enum Tone { Ngang, Acute, Grave, Hook, Tilde, Dot }
pub enum Case { Lower, Upper }
```

Why: every charset is then a *projection* of the same value, tone placement is a property of the
syllable (not of the string), and round-trip tests are meaningful.

Invariants:

- `Shape::Horn` applies only to `O`/`U`; `Breve` only to `A`; `Circumflex` to `A/E/O`.
- `Tone::Ngang` means "no mark"; it is the absence of a tone, not a character.
- At most one tone and one shape per character.
- `Plain` holds everything else (digits, punctuation, Latin letters that are not Vietnamese, emoji),
  and is passed through untouched.

---

## 2. Unicode output

| Target | Description | Use |
|---|---|---|
| `unicode_nfc` (default) | Precomposed Vietnamese (U+1EA0–U+1EF9 and friends) | Everywhere |
| `unicode_nfd` | Base letter + combining marks | Legacy tools, some macOS text pipelines, "Unicode tổ hợp" |
| `utf8_literal` | Escaped byte string (`\u1EC7` style or raw UTF-8 bytes as text) | Web forms that expect escapes |
| `ncr_decimal`, `ncr_hex` | HTML numeric character references | Old web editors |

Rules:

1. **NFC by default.** Vietnamese has precomposed forms for every letter; NFD is never required for
   correctness, only for compatibility.
2. **Compare in NFC.** When the adapter supplies surrounding text for the safety check, normalize to
   NFC before comparing with `token.output` (which is always NFC).
3. **Count in code points.** Deletion effects use code points; in NFC a Vietnamese letter is 1. The
   common prefix of two renderings is found at grapheme-cluster granularity, so a replacement never
   splits a letter, but the count that leaves the engine is in code points — the same unit in the
   engine, the session, the C ABI and the host ([07 §10](07-spec-engine.md)).
4. **Never mix normal forms** in one commit.
5. **Do not hand-roll normalization.** Use `unicode-normalization` (`unicode-normalization` is
   `(MIT OR Apache-2.0) AND Unicode-3.0`). **[F]**

Combining marks relevant to Vietnamese (for the NFD path only): circumflex U+0302, breve U+0306, horn
U+031B, grave U+0300, acute U+0301, tilde U+0303, hook above U+0309, dot below U+0323. The canonical
ordering is handled by the library; our tests cover double-diacritic letters (`ế`, `ỡ`, `ự`).

---

## 3. Platform text limits (why Unicode-only in v1)

| Platform | Text path | Encoding constraint | Consequence |
|---|---|---|---|
| Windows TSF | `ITfRange::SetText` with `WCHAR` | UTF-16 only | No way to insert TCVN3 bytes as text |
| IBus | D-Bus `s` (string) | Must be valid UTF-8 | Legacy bytes rejected/mangled |
| Fcitx 5 | `commitString` | UTF-8 | Same |
| Wayland `text-input` | UTF-8 string, ≤ 4000 bytes per message | UTF-8 | Same |
| macOS IMK | `NSString` / `insertText:` | UTF-16 internally | Same |

Sources: IBus engine API `commit_text` takes `IBusText` (UTF-8); Wayland input-method v2 documents
UTF-8 strings with a 4000-byte message limit; TSF uses UTF-16 `WCHAR`. **[F]**

Therefore a "TCVN3 live typing" mode would require injecting **keystrokes** (the hook approach we
rejected) or clipboard tricks. It is deliberately not in v1.

---

## 4. Legacy encodings: assessment

| Encoding | Kind | Live typing feasibility | Converter feasibility | Notes |
|---|---|---|---|---|
| **TCVN3 (ABC)** | 8-bit, font-specific glyph slots | Windows only, via injection | Yes (byte mapping table) | Still used in Vietnamese government legacy documents; fonts `.VnTime` |
| **VNI-Windows** | 8-bit, font-specific | Windows only | Yes | Paired with VNI-Times fonts |
| **VISCII** | 8-bit, standardised | No | Yes | Public standard, derivable |
| **VPS** | 8-bit | No | Yes | Older; low demand |
| **BK HCM1 / HCM2** | 8-bit | No | Yes | University encodings; low demand |
| **Vietware-X / -F** | 8-bit | No | Yes | Low demand |
| **CP1258** | Windows code page with combining marks | Partial | Yes | Mixed precomposed/composed; tricky but documented |
| **VIQR / VIQR\*** | 7-bit ASCII text | Yes (it is ASCII) | Yes | Useful for email/legacy systems |
| **NCR decimal/hex, UTF-8 literal, "Unicode CString"** | ASCII escapes | Yes (ASCII) | Yes | For web editors that reject raw Unicode |

**Recommendation [A]:**

1. v1 live output: **Unicode NFC** only, plus optional **NFD** and **VIQR/ASCII-escape** output modes
   (they are plain text and safe on every platform).
2. Ship a **converter** for legacy 8-bit encodings: file conversion first (Phase 5), clipboard second.
3. Revisit Windows live TCVN3 only if user research shows demand and only as an explicit opt-in
   injection mode, with its own threat model entry.

**Why this is the right trade-off:** the brief says "assess legacy encodings separately". Legacy live
typing is a 1990s font hack that cannot be delivered through any modern text API, breaks copy/paste,
search, and accessibility, and would force a hook back into the architecture.

---

## 5. Charset API

```rust
pub trait Charset {
    fn id(&self) -> CharsetId;
    fn kind(&self) -> CharsetKind; // Unicode | AsciiEscape | LegacyByte
    fn encode(&self, text: &VietText, out: &mut String) -> Result<(), EncodeError>;
    fn decode(&self, input: &str) -> Result<VietText, DecodeError>;
    fn can_encode(&self, text: &VietText) -> bool;
}
```

Rules:

- `encode` is total for Unicode charsets and **fallible** for legacy ones (unmapped characters, e.g.
  `đ` in some encodings, or letters outside the table). Failure is explicit, never a replacement char.
- `decode` uses longest-match and refuses to guess ambiguous byte sequences (documented per charset).
- Both directions are property-tested: `decode(encode(x)) == x` for every character the charset claims
  to support.
- Charset tables live in `data/charsets/*.toml`, generated by a script from published mappings, with
  the source recorded in the file header. **No tables copied from GPL projects.**

---

## 6. Vietnamese character inventory (test matrix)

The engine must handle, for every base letter:

- 12 vowels: `a ă â e ê i o ô ơ u ư y`
- 6 tones × applicable vowels (some combinations are unattested but must not crash)
- `đ/Đ`
- Uppercase for all of the above (`Á`, `Ằ`, `Ỹ`, …)
- NFD forms of all of the above
- The full 29-letter alphabet as plain letters

Test generation: enumerate `Base × Shape × Tone × Case`, assert round-trip through NFC/NFD and through
the method layer, and assert no character is silently dropped. Exact expected count is asserted by the
test (the inventory is generated, not hand-listed).

Also covered:

| Case | Requirement |
|---|---|
| `y` vs `i` spelling variants (`Mỹ`/`Mĩ`) | Both accepted as input; never "corrected" automatically |
| Loanwords (`pizza`, `café`) | Pass through; tone keys inside a non-Vietnamese token stay literal |
| Emoji / surrogate pairs | Never inside a token; pass through unchanged |
| Zero-width joiner / combining marks from other scripts | Pass through; do not normalize user text we did not produce |
| Mixed scripts in one token (`abc漢`) | Token ends at the first non-Vietnamese character |

---

## 7. Conversion tool (Phase 5)

CLI/UX contract:

```
drakey-cli convert --from unicode --to tcvn3 --in input.txt --out output.txt [--report]
```

- Reports every unmapped character with line/column; never silently substitutes.
- Refuses to convert if the detected source encoding is ambiguous (unless `--force`).
- Clipboard mode (settings app) shows a preview and requires explicit confirmation.
- No network, no telemetry.

**Unknowns:** exact TCVN3/VNI byte tables must be derived from published specifications and validated
against real documents in the Phase 5 lab; do not assume a single canonical mapping (font variants
exist). **[?]**

---

## 8. Verification gates

| Test | Gate |
|---|---|
| Round-trip NFC ↔ NFD for the full inventory | Phase 1 |
| Method output always valid NFC | Phase 1 |
| Deletion counts equal code-point length of emitted text | Phase 1 |
| Surrounding-text comparison normalizes NFD input | Phase 1 |
| Legacy charset tables: 100 % of mapped characters round-trip | Phase 5 |
| Converter reports all unmapped characters | Phase 5 |
| No charset stage can panic on arbitrary UTF-8 | Phase 1 (fuzz) |
