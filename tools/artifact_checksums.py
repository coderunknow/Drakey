#!/usr/bin/env python3
"""Create and verify SHA-256 records for the small CI binary bundle."""

from __future__ import annotations

import argparse
import hashlib
import hmac
import re
import sys
from pathlib import Path
from typing import Sequence

_MANIFEST = "SHA256SUMS"
_DIGEST = re.compile(r"[0-9a-f]{64}\Z")
_CHUNK_SIZE = 1024 * 1024


def _validated_names(names: Sequence[str]) -> tuple[str, ...]:
    names = tuple(names)
    if not names:
        raise ValueError("at least one artifact filename is required")
    if len(set(names)) != len(names):
        raise ValueError("artifact filenames must be unique")
    for name in names:
        if (
            not name
            or name in {".", "..", _MANIFEST}
            or Path(name).name != name
            or "/" in name
            or "\\" in name
        ):
            raise ValueError(f"invalid artifact filename: {name!r}")
    return tuple(sorted(names))


def _digest(path: Path) -> str:
    if path.is_symlink():
        raise ValueError(f"artifact file is a symlink: {path}")
    if not path.is_file():
        raise ValueError(f"not a regular artifact file: {path} (exists={path.exists()})")
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(_CHUNK_SIZE):
            digest.update(chunk)
    return digest.hexdigest()


def write_manifest(directory: Path, names: Sequence[str]) -> Path:
    """Write deterministic SHA256SUMS lines for explicitly named binaries."""
    manifest = directory / _MANIFEST
    rows = [f"{_digest(directory / name)}  {name}" for name in _validated_names(names)]
    manifest.write_text("\n".join(rows) + "\n", encoding="ascii", newline="\n")
    return manifest


def verify_manifest(directory: Path, names: Sequence[str]) -> None:
    """Reject missing, extra, unsafe, or byte-mismatched manifest entries."""
    expected_names = _validated_names(names)
    manifest = directory / _MANIFEST
    try:
        lines = manifest.read_text(encoding="ascii").splitlines()
    except (OSError, UnicodeError) as error:
        raise ValueError(f"cannot read {manifest.name}: {error}") from error

    entries: dict[str, str] = {}
    for number, line in enumerate(lines, start=1):
        digest, separator, name = line.partition("  ")
        if not separator or not _DIGEST.fullmatch(digest):
            raise ValueError(f"malformed {manifest.name} line {number}")
        if name in entries:
            raise ValueError(f"duplicate filename in {manifest.name}: {name!r}")
        _validated_names((name,))
        entries[name] = digest

    if tuple(sorted(entries)) != expected_names:
        raise ValueError(
            f"{manifest.name} must contain exactly {expected_names!r}; got {tuple(sorted(entries))!r}"
        )
    for name in expected_names:
        actual = _digest(directory / name)
        if not hmac.compare_digest(entries[name], actual):
            raise ValueError(f"SHA-256 mismatch for {name}")


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("write", "verify"))
    parser.add_argument("directory", type=Path)
    parser.add_argument("filenames", nargs="+")
    args = parser.parse_args(argv)
    try:
        if args.operation == "write":
            manifest = write_manifest(args.directory, args.filenames)
            print(f"wrote {manifest}")
        else:
            verify_manifest(args.directory, args.filenames)
            print("SHA-256 verified")
    except (OSError, ValueError) as error:
        print(f"artifact checksum error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
