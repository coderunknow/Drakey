#!/usr/bin/env python3
"""Checks the golden transcripts against the model of the engine.

The model in `tools/simulate.py` is a copy of the rules of the engine. This
script compares the model with every row of the shipped corpora; a mismatch
is either a wrong expectation in the corpus or a divergence between the model
and the engine, and both must be looked at.

Usage: tools/check_transcripts.py [file.tsv ...]
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from simulate import render  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "crates" / "drakey-core" / "tests" / "data"

CORPORA = {
    "telex.tsv": "telex",
    "simple-telex.tsv": "simple-telex",
    "vni.tsv": "vni",
    "viqr.tsv": "viqr",
}


def rows(path: Path) -> list[tuple[int, str, str]]:
    out = []
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        keys, _, expected = line.partition("\t")
        out.append((number, keys, expected))
    return out


def main(argv: list[str]) -> int:
    files = argv[1:] or [str(DATA / name) for name in CORPORA]
    failures = 0
    checked = 0
    for name in files:
        path = Path(name)
        method = CORPORA.get(path.name)
        if method is None:
            print(f"{path}: unknown corpus", file=sys.stderr)
            return 2
        for number, keys, expected in rows(path):
            checked += 1
            actual = render(keys, method)
            if actual != expected:
                failures += 1
                print(f"{path.name}:{number}: `{keys}` -> `{actual}`, expected `{expected}`")
    print(f"{checked} rows checked, {failures} mismatched")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
