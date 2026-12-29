"""Only an exact, pinned WinRust release may populate an empty tools directory."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from scripts import winrust_tools as tools


class TestWinRust(unittest.TestCase):
    def test_hash_and_bounds_fail_closed(self):
        blob = b"abc"
        digest = hashlib.sha256(blob).hexdigest()
        self.assertEqual(tools.checked(blob, 3, digest), blob)
        for size, checksum in [(4, digest), (3, "d" * 64)]:
            with self.assertRaises(ValueError):
                tools.checked(blob, size, checksum)

    def test_no_overwriting_user_files(self):
        with tempfile.TemporaryDirectory() as parent:
            target = Path(parent) / "tools"
            files = {"app.exe": b"demo"}
            tools.stage(target, files)
            tools.stage(target, files)
            self.assertEqual((target / "app.exe").read_bytes(), b"demo")
            with self.assertRaises(FileExistsError):
                tools.stage(target, {"app.exe": b"other"})
            (target / "other.dll").write_bytes(b"fixture")
            with self.assertRaises(FileExistsError):
                tools.stage(target, files)

    def test_package_is_never_executed_or_trusted_by_name(self):
        with tempfile.TemporaryDirectory() as parent:
            root = Path(parent)
            package = root / "WinRust.exe"
            package.write_bytes(b"MZ")
            with self.assertRaises(ValueError):
                tools.install(root, package)
            self.assertFalse((root / "tools").exists())


if __name__ == "__main__":
    unittest.main()
