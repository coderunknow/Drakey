"""English passthrough false-positive rate (M4) under the Python model.

Each word is typed followed by a space, which commits it. A word is a false
positive when the model's buffer differs from the word the user typed.

usage: python3 tools/passthrough_eval.py <wordlist.txt> [method ...]
The word list is one lowercase word per line; words with characters outside
a-z are skipped. The list is not stored in the repository.
"""
import hashlib
import importlib.util
import pathlib
import re
import sys

spec = importlib.util.spec_from_file_location(
    "sim", pathlib.Path(__file__).with_name("simulate.py")
)
sim = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sim)

METHODS = ["telex", "simple-telex", "vni", "viqr"]


def main(argv):
    if not argv:
        print(__doc__)
        return 2
    path = pathlib.Path(argv[0])
    methods = argv[1:] or METHODS
    data = path.read_bytes()
    words = [w for w in data.decode("utf-8").split() if re.fullmatch(r"[a-z]+", w)]
    if not words:
        print("the list has no lowercase words a-z", file=sys.stderr)
        return 1
    print(f"list sha256 {hashlib.sha256(data).hexdigest()[:16]} words {len(words)}")
    for method in methods:
        changed = [w for w in words if sim.render(w + " ", method) != w + " "]
        rate = 100.0 * len(changed) / len(words)
        print(f"{method}: {len(changed)} of {len(words)} changed ({rate:.2f} %)")
        for w in changed[:20]:
            print(f"  {w} -> {sim.render(w + ' ', method)[:-1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
