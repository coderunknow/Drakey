# English passthrough (M4): model measurement

**Status: not met; a documented non-goal for the MVP** (owner decision, 2026-12-14). The measurement stays as evidence.

**Status (measurement): not met.** M4 requires an English passthrough false-positive rate ≤ 0.5 % on 2,000 words.
The measured rates below are far above that.

## What was measured

- **Word list:** `wordfreq` 3.1.1, `top_n_list('en', 2000)`, kept where the word matches `[a-z]+`.
  That leaves **1,951 words** (49 entries were dropped for apostrophes, digits, or non-ASCII
  letters). The list is not in the repository. The file written locally has SHA-256 prefix
  `dd1749beefa018f6`.
- **Procedure:** each word is typed followed by a space, which commits it. A word is a false positive
  when the buffer differs from the typed word. `tools/passthrough_eval.py` does this.
- **Engine:** the Python model `tools/simulate.py`. It is the corpus oracle, but it is **not** the Rust
  engine. The Rust engine has not run this measurement.
- **Machine and date:** sandbox, Linux x86-64, 2026-12-14. The model is deterministic, so no repetitions were needed.

## Results

| Method | Changed words | Rate | Target |
|---|---|---|---|
| Telex | 1,079 of 1,951 | 55.30 % | ≤ 0.5 % |
| Simple Telex | 1,024 of 1,951 | 52.49 % | ≤ 0.5 % |
| VNI | 0 of 1,951 | 0.00 % | ≤ 0.5 % (alphabetic words contain no digits, so this is trivially zero) |
| VIQR | 7 of 1,951 | 0.36 % | ≤ 0.5 % (met; `dd` → `đ` changes `add`, `middle`, `address`) |

Telex examples: `of`→`ò`, `is`→`í`, `for`→`fỏ`, `with`→`ưith`, `as`→`á`, `we`→`ưe`, `will`→`ưill`.

## Why

Telex and Simple Telex turn tone and shape keys into Vietnamese marks whenever the letters form a
valid-looking syllable. Many common English words do, so the engine composes them. Separating
English from Vietnamese needs a word list (English or Vietnamese), and the MVP scope says "no
dictionary" (`docs/planning/20-criteria.md` §1.1). M4 and that scope conflict. The owner decided on
2026-12-14 that M4 is a documented non-goal for the MVP. A dictionary would need a licensed word list (D5 in
`docs/planning/21-open-decisions.md`) and a new scope decision; no rule change is made to fake the rate.

## Reproduce

```
python3 tools/passthrough_eval.py <wordlist.txt> [method ...]
```

The word list is one lowercase word per line.
