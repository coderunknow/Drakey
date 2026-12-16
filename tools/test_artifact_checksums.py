from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

_SCRIPT = Path(__file__).with_name("artifact_checksums.py")
_SPEC = importlib.util.spec_from_file_location("artifact_checksums", _SCRIPT)
if _SPEC is None or _SPEC.loader is None:
    raise RuntimeError("cannot load artifact_checksums.py")
_MODULE = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(_MODULE)


class ArtifactChecksumTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary_directory = tempfile.TemporaryDirectory()
        self.directory = Path(self.temporary_directory.name)
        (self.directory / "drakey").write_bytes(b"CLI binary\x00")
        (self.directory / "drakey-settings").write_bytes(b"settings binary\x00")
        self.names = ("drakey", "drakey-settings")

    def tearDown(self) -> None:
        self.temporary_directory.cleanup()

    def test_written_manifest_verifies_deterministically(self) -> None:
        first = _MODULE.write_manifest(self.directory, self.names).read_bytes()
        second = _MODULE.write_manifest(self.directory, reversed(self.names)).read_bytes()
        self.assertEqual(first, second)
        _MODULE.verify_manifest(self.directory, self.names)

    def test_modified_binary_is_rejected(self) -> None:
        _MODULE.write_manifest(self.directory, self.names)
        (self.directory / "drakey").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "SHA-256 mismatch for drakey"):
            _MODULE.verify_manifest(self.directory, self.names)

    def test_manifest_cannot_escape_artifact_directory(self) -> None:
        (self.directory / "SHA256SUMS").write_text("0" * 64 + "  ../outside\n")
        with self.assertRaisesRegex(ValueError, "invalid artifact filename"):
            _MODULE.verify_manifest(self.directory, self.names)

    def test_missing_and_unexpected_entries_are_rejected(self) -> None:
        (self.directory / "SHA256SUMS").write_text("0" * 64 + "  drakey\n")
        with self.assertRaisesRegex(ValueError, "must contain exactly"):
            _MODULE.verify_manifest(self.directory, self.names)

    def test_symlink_artifact_is_rejected(self) -> None:
        link = self.directory / "drakey-settings"
        link.unlink()
        target = self.directory / "target"
        target.write_bytes(b"settings binary\x00")
        link.symlink_to(target)
        with self.assertRaisesRegex(ValueError, "not a regular artifact file"):
            _MODULE.write_manifest(self.directory, self.names)


if __name__ == "__main__":
    unittest.main()
