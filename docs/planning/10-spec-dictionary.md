# 10 — Dictionary, learning and local storage specification

**Status:** Draft · **Date:** 2026-12-13 · **Scope:** `drakey-dict` (feature-gated), settings app
**Non-goal:** no dictionary is required for MVP typing (rule-based validation only, ADR-0008).

---

## 1. Why a file format and not a database

Constraints that decide this:

1. **Windows runs one DLL per host process.** Fifteen apps must not mean fifteen copies of a 20 MB
   dictionary. A read-only **mmap** of one file lets the OS page cache share physical pages across
   processes. **[A]**
2. **The key path must never block.** Lookup must be O(length) with no allocation and no I/O after the
   first touch.
3. **The data is read-mostly.** Base dictionary changes only on upgrade; user learning is append-only.
4. **Privacy.** Fewer formats, fewer parsers, no SQL engine, no network.

Hence: an immutable base dictionary file + a tiny append-only journal. No SQLite, no embedded KV store
(see [06 §2](06-rust-stack-and-licenses.md)).

---

## 2. Base dictionary container (`DKD1`)

```
offset  size  field
0       4     magic "DKD1"
4       2     format_version (u16, little endian)
6       2     flags (bit0: sorted keys, bit1: has_frequencies)
8       4     entry_count
12      4     keys_offset
16      4     keys_len
20      4     payload_offset
24      4     payload_len
28      4     crc32 of everything after this header
32      ...   keys section: concatenated UTF-8 keys + u32 offsets table
...     ...   payload section: u32 frequency + u16 flags per entry
```

- Little-endian, fixed layout, no pointers, no lengths in native `usize`.
- Every offset is validated against file length on load; a malformed file is rejected, not trusted.
- The file is opened read-only and mapped; on Windows the mapping is shared by all processes.
- Lookup: binary search over the offset table → compare key bytes → index into payload.
- **No allocation on lookup.** The caller supplies a scratch buffer for the result key if needed.
- **Versioning:** `format_version` mismatch ⇒ refuse to load, fall back to no dictionary, log locally.
- **Integrity:** CRC32 over the body; a corrupt file is ignored (never partially used).

Sizing (provisional): 50k Vietnamese syllables/words ≈ 1–2 MB; 200k words ≈ 5–8 MB. Exact numbers are
measured in Phase 4.

---

## 3. Learning journal (`learning.log`)

Purpose: local-only ranking of words the user actually types (for completion/prediction in later
phases). Design goals: crash-safe, append-only, multi-process safe, bounded, text-minimising.

```
record (variable length, little endian)
u32  crc32 of (version..payload)
u16  version = 1
u16  kind      // 1 = word hit, 2 = candidate chosen, 3 = macro used
u32  key_id    // stable hash of the word (or dictionary entry id)
u16  weight    // saturating counter delta (normally 1)
u32  day       // days since epoch, coarse time bucket (no timestamps)
u16  len       // payload length
[u8] payload   // optional: UTF-8 word, only if user enabled "personal words"
```

Rules:

1. **Default: IDs only.** `key_id` is a 32-bit hash (with collision handling documented); the raw word
   is not stored. This means the journal reveals frequency patterns but not content.
2. **Personal words are opt-in.** When enabled, the word is stored read-only for the user, file mode
   `0600`/ACL user-only, and never leaves the machine.
3. **Append-only with advisory lock.** Writers take an exclusive lock for the duration of one record
   write; readers tolerate torn tails (CRC check skips the last partial record).
4. **Coarse time.** Only a day bucket is stored — enough for decay, not enough for behavioural
   profiling.
5. **Bounded.** At 4 MB the settings app compacts: aggregate to a snapshot file, atomically replace,
   archive the old journal once (one generation) or delete it.
6. **No identifiers.** No machine ID, no user name, no process name, no application name in the
   journal. (Per-app *settings* may name an executable; per-app *learning* must not.)

### 3.1 Cross-process behaviour (Windows-specific)

- x86 and x64 DLLs may run concurrently (documented by Microsoft). **[F]**
- Each process keeps an in-memory overlay of its own recent hits; it appends to the journal at most
  once per N seconds (N = 5, configurable) or on focus loss.
- Conflicts are impossible by construction: records are commutative counters keyed by `key_id`.
- Compaction happens only in the settings app, which takes the exclusive lock.

---

## 4. Ranking model (Phase 4)

- Score = `base_frequency` (from dictionary) + `user_frequency` (decayed journal hits) + context bonus.
- Decay: half-life of 30 days on the day bucket; no timestamps needed.
- Deterministic given (journal, dictionary, context); ties broken by lexicographic order (never by
  hash map iteration order).
- All scoring is local; no model downloads unless the user explicitly imports a file.

---

## 5. Privacy rules for storage (absolute)

1. No typed text is written to disk unless the user enables personal words **and** the word is added to
   their personal dictionary.
2. No application names, window titles, or surrounding text are ever written to the journal or logs.
3. Logs are text-free by default: counters, error codes, versions, timings. Never key sequences.
4. Secure fields: no learning, no dictionary writes, no candidate UI ([16](16-privacy-security.md)).
5. Deleting "my data" in settings removes journal, personal words, logs and caches; verified by a test
   that scans the data directory afterwards.

---

## 6. Dictionary management (settings app)

| Action | Behaviour |
|---|---|
| Import word list | Validate (UTF-8, NFC, Vietnamese syllables), report rejects, merge locally |
| Export personal words | Plain text file chosen by the user; explicit action only |
| Enable/disable dictionaries | Per-dictionary toggle; base dictionary is read-only |
| Rebuild index | Delete derived files; rebuild from source lists; atomic |
| Show storage usage | Per-file sizes; no content shown unless personal words are opened |

**No automatic download.** A future "install dictionary pack" feature must be a user-initiated file
import; the engine itself never performs network I/O.

---

## 7. Licensing gate (blocker)

The base dictionary is **not** part of MVP. To ship it, one of these must be resolved:

- a permissively licensed Vietnamese word list (MIT/Apache/CC0/CC-BY with acceptable attribution),
- a word list generated by us from a permissively licensed corpus,
- user-provided lists only.

Candidates exist but each must be licence-verified before use (see [21](21-open-decisions.md) D5). A
CC-BY-SA list would force share-alike on a derived database — treat as unacceptable without legal
review.

---

## 8. API surface (internal, not FFI)

```rust
pub struct Dictionary { /* mmap-backed, Send + Sync */ }

impl Dictionary {
    pub fn open(path: &Path) -> Result<Self, DictError>;
    pub fn lookup(&self, word: &str) -> Option<Entry>;      // no allocation
    pub fn prefix(&self, prefix: &str, out: &mut [EntryRef]) -> usize;
    pub fn len(&self) -> usize;
}

pub struct Learning { /* journal-backed */ }
impl Learning {
    pub fn record(&self, kind: RecordKind, key_id: u32, weight: u16);
    pub fn score(&self, key_id: u32) -> u32;
    pub fn flush(&self) -> Result<(), IoError>;
    pub fn compact(&self, dict: &Dictionary) -> Result<(), IoError>;
}
```

Wiring: `drakey-suggest` consumes `Dictionary` + `Learning`; `drakey-session` only calls
`drakey-suggest` when the feature is enabled and the field is not secure.

---

## 9. Performance targets (provisional)

| Operation | Target |
|---|---|
| Open + mmap base dictionary | ≤ 1 ms |
| First lookup (cold page) | ≤ 2 ms |
| Steady-state lookup | ≤ 100 ns |
| Journal append (batched) | ≤ 200 µs per record |
| Journal load (4 MB) | ≤ 20 ms, off the key path |
| Memory per process beyond mmap | ≤ 64 KB |

---

## 10. Tests

| Test | Gate |
|---|---|
| Corrupt/truncated/wrong-magic files rejected without panic | Phase 4 |
| CRC catches single-bit flips (property test) | Phase 4 |
| Concurrent appends from 4 processes (Windows lab) | Phase 4 |
| Torn-tail recovery | Phase 4 |
| Journal compaction preserves scores (±1) | Phase 4 |
| "Delete my data" leaves no word content on disk | Phase 4 |
| Lookup/prefix fuzz with arbitrary UTF-8 | Phase 4 |
| Licence audit of every shipped data file | every release |
