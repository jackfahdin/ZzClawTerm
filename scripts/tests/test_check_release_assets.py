from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path


CI_SCRIPTS = Path(__file__).resolve().parents[1] / "ci"
sys.path.insert(0, str(CI_SCRIPTS))

import check_release_assets  # noqa: E402


class CheckReleaseAssetsTests(unittest.TestCase):
    def test_release_matrix_includes_both_compatibility_builds_and_only_stable_msi(self) -> None:
        for version, count in (("0.3.3", 20), ("0.3.4-rc.1", 18)):
            with self.subTest(version=version), tempfile.TemporaryDirectory() as temporary:
                directory = Path(temporary)
                native = check_release_assets.expected_artifacts(version)
                self.assertEqual(len(native), count - 4)
                for name in native:
                    (directory / name).touch()
                args = ["--dist", str(directory), "--version", version]
                self.assertEqual(check_release_assets.main(args), 0)
                args.append("--include-focal")
                for arch in ("x64", "arm64"):
                    for suffix in ("deb", "tar.gz"):
                        with contextlib.redirect_stderr(io.StringIO()):
                            self.assertEqual(check_release_assets.main(args), 1)
                        (directory / f"ZzClawTerm_{version}_linux_{arch}_glibc231.{suffix}").touch()
                self.assertEqual(check_release_assets.main(args), 0)

                (directory / "unexpected.zip").touch()
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(check_release_assets.main(args), 1)
                (directory / "unexpected.zip").unlink()
                (directory / f"ZzClawTerm_{version}_linux_arm64.deb").unlink()
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(check_release_assets.main(args), 1)


if __name__ == "__main__":
    unittest.main()
