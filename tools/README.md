# Development tools

The tools in this directory are aids for working on the project; they are not
part of the build and nothing in `crates/` depends on them.

| Tool | What it does |
|---|---|
| `simulate.py` | A model of the composition engine: the letter model, the tone placement, the rules of the four methods and the keystroke loop. |
| `check_transcripts.py` | Runs the model over the golden transcripts and reports every row that does not match. |
| `artifact_checksums.py` | Writes or verifies a deterministic SHA-256 manifest for explicitly named CI binaries. |

## Why a second implementation

The Rust engine is the authority: the corpora are checked by `drakey check`
in CI, and the model is checked against the same corpora. A row that both
accept is a row the engine and the model agree on.

The model makes it possible to write a transcript row without a Rust
toolchain: the expectation is computed, read, and only then committed. The
model is a copy of the rules, so it can drift from the engine; the CI check
is what keeps the drift visible, and a mismatch is fixed in the model, in the
engine, or in both.

## Usage

```sh
python3 tools/check_transcripts.py                      # every corpus
python3 tools/check_transcripts.py path/to/rows.tsv     # one file
```

The script prints one line per mismatching row and exits non-zero when a row
does not match.
