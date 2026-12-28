from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/release"))

import diagnostic_source  # noqa: E402
import package_diagnostic  # noqa: E402


SOURCE_FILES = [
    "crates/zzclawterm-core/src/lib.rs",
    "crates/zzclawterm-app/src/lib.rs",
    "crates/zzclawterm-app/src/main.rs",
    "crates/zzclawterm-app/src/crash_report.rs",
    "crates/zzclawterm-desktop/src/features/connections/connection_runtime/editor.rs",
    "crates/zzclawterm-desktop/src/features/connections/connection_runtime/window.rs",
    "crates/zzclawterm-desktop/src/features/session/session_runtime/background.rs",
    "crates/zzclawterm-transport/src/session.rs",
    "crates/zzclawterm-terminal-gpui/src/element/mod.rs",
]


def populate(source: Path) -> None:
    for name in SOURCE_FILES:
        data = (ROOT / name).read_bytes()
        path = source / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


class DiagnosticSourceTests(unittest.TestCase):
    def test_overlay_supports_current_source_without_manifest_changes(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            populate(source)
            changed = diagnostic_source.apply_overlay(source)
            self.assertEqual(set(changed), set(SOURCE_FILES) | {
                "crates/zzclawterm-core/src/diagnostic_probe.rs",
                "crates/zzclawterm-app/src/diagnostic_build.rs",
            })
            element = (source / "crates/zzclawterm-terminal-gpui/src/element/mod.rs").read_text(encoding="utf-8")
            self.assertEqual(element.count("Stage::TerminalShape);"), 3)
            self.assertEqual(element.count("Stage::TerminalShaped);"), 3)
            main = (source / "crates/zzclawterm-app/src/main.rs").read_text(encoding="utf-8")
            self.assertLess(main.index("run_self_test_if_requested"), main.index("AppRuntime::resolve"))
            report = (source / "crates/zzclawterm-app/src/crash_report.rs").read_text(encoding="utf-8")
            self.assertIn("Thread-Name: <redacted>", report)
            self.assertLess(report.index("redacted string panic payload"), report.index("diagnostic_probe::write_snapshot"))
            self.assertLess(report.index("diagnostic_probe::write_snapshot"), report.index("Backtrace:"))
            # Unknown revisions and accidental double application fail closed.
            with self.assertRaises(ValueError):
                diagnostic_source.apply_overlay(source)


    def test_unknown_anchor_leaves_all_source_files_untouched(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            populate(source)
            file = source / SOURCE_FILES[-1]
            file.write_text(file.read_text(encoding="utf-8").replace("fn prepaint(", "fn renamed_prepaint("), encoding="utf-8")
            before = {name: (source / name).read_bytes() for name in SOURCE_FILES}
            with self.assertRaisesRegex(ValueError, "prepaint"):
                diagnostic_source.apply_overlay(source)
            self.assertEqual(before, {name: (source / name).read_bytes() for name in SOURCE_FILES})
            self.assertFalse((source / "crates/zzclawterm-core/src/diagnostic_probe.rs").exists())

    def test_missing_or_duplicate_pty_implementation_leaves_sources_untouched(self) -> None:
        for duplicate in [False, True]:
            with self.subTest(duplicate=duplicate), tempfile.TemporaryDirectory() as directory:
                source = Path(directory)
                populate(source)
                transport = source / "crates/zzclawterm-transport/src/session.rs"
                if duplicate:
                    transport.with_name("duplicate.rs").write_bytes(transport.read_bytes())
                else:
                    transport.write_text("// PTY implementation moved unexpectedly\n", encoding="utf-8")
                before = {path: path.read_bytes() for path in source.rglob("*.rs")}
                with self.assertRaisesRegex(ValueError, "expected one implementation"):
                    diagnostic_source.apply_overlay(source)
                self.assertEqual(before, {path: path.read_bytes() for path in source.rglob("*.rs")})

    def test_diagnostic_uses_selected_source_portable_contract(self) -> None:
        contract = package_diagnostic.portable_contract(ROOT)
        self.assertEqual(contract["helper_files"], ["zzclawterm-mcp.exe"])
        self.assertIn("conpty/x64/arm64/OpenConsole.exe", contract["conpty_files"][package_diagnostic.TARGET])
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            with self.assertRaises(FileNotFoundError):
                package_diagnostic.portable_contract(source)
            manifest = source / "crates/zzclawterm-core/src/packaging/windows-portable.json"
            manifest.parent.mkdir(parents=True)
            manifest.write_text('{"helper_files": ["fixture.exe"]}', encoding="utf-8")
            self.assertEqual(package_diagnostic.portable_contract(source)["helper_files"], ["fixture.exe"])

    def test_build_flags_override_inherited_symbol_stripping_for_dependencies(self) -> None:
        with patch.dict(os.environ, {"RUSTFLAGS": "-C strip=symbols", "CARGO_ENCODED_RUSTFLAGS": "-C\x1fdebuginfo=0"}):
            environment = package_diagnostic.build_environment(Path("diagnostic-build"), {
                "diagnostic_id": "test", "source_sha": "source", "instrumentation_sha256": "patch",
                "rustc": "rustc test\ncommit-hash: test",
            })
        self.assertNotIn("RUSTFLAGS", environment)
        self.assertIn("debuginfo=2", environment["CARGO_ENCODED_RUSTFLAGS"])
        self.assertIn("strip=none", environment["CARGO_ENCODED_RUSTFLAGS"])
        self.assertIn("target-feature=+crt-static", environment["CARGO_ENCODED_RUSTFLAGS"])


@unittest.skipUnless(shutil.which("rustc"), "requires Rust")
class DiagnosticRuntimeTests(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "win32" and shutil.which("cargo"), "requires Windows and Cargo")
    def test_helper_pdb_name_matches_real_cargo_output(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            (source / "src").mkdir()
            (source / "Cargo.toml").write_text(
                '[package]\nname="zzclawterm-test-helper"\nversion="0.1.0"\nedition="2024"\n',
                encoding="utf-8")
            (source / "src/main.rs").write_text("fn main() {}\n", encoding="utf-8")
            subprocess.run(["cargo", "build", "--offline"], cwd=source,
                           env={**os.environ, "CARGO_TARGET_DIR": str(source / "target")},
                           check=True, capture_output=True, timeout=60)
            executable = source / "target/debug/zzclawterm-test-helper.exe"
            self.assertTrue(executable.is_file())
            self.assertTrue(package_diagnostic.cargo_pdb_path(executable).is_file())

    def test_breadcrumbs_remain_bounded_and_survive_repeated_frames(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            shutil.copy2(diagnostic_source.TEMPLATES / "diagnostic_probe.rs", source)
            (source / "lib.rs").write_text("mod diagnostic_probe;\n", encoding="utf-8")
            executable = source / ("probe-tests.exe" if sys.platform == "win32" else "probe-tests")
            subprocess.run(["rustc", "--edition=2024", "--test", "lib.rs", "-o", str(executable)],
                           cwd=source, check=True, capture_output=True)
            subprocess.run([str(executable)], cwd=source, check=True, capture_output=True)

    def test_real_panic_hook_writes_metadata_and_probes_before_backtrace(self) -> None:
        # Compile the production hook and diagnostic modules without linking
        # GPUI. This checks the actual Rust API contracts, not a mock formatter.
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            populate(source)
            diagnostic_source.apply_overlay(source)
            shutil.copy2(source / "crates/zzclawterm-app/src/crash_report.rs", source)
            shutil.copy2(diagnostic_source.TEMPLATES / "diagnostic_build.rs", source)
            shutil.copy2(diagnostic_source.TEMPLATES / "diagnostic_probe.rs", source)
            (source / "main.rs").write_text(
                "extern crate self as zzclawterm_core;\n"
                "pub mod diagnostic_probe; mod diagnostic_build; mod crash_report;\n"
                "fn main() { assert!(diagnostic_build::run_self_test_if_requested().unwrap()); }\n",
                encoding="utf-8")
            environment = {**os.environ, "CARGO_PKG_VERSION": "2.0.1",
                           "ZZCLAWTERM_DIAGNOSTIC_ID": "test-1065", "ZZCLAWTERM_DIAGNOSTIC_SOURCE": "source",
                           "ZZCLAWTERM_DIAGNOSTIC_PATCH": "patch", "ZZCLAWTERM_DIAGNOSTIC_RUSTC": "test-rustc"}
            executable = source / ("probe.exe" if sys.platform == "win32" else "probe")
            subprocess.run(["rustc", "--edition=2024", "--crate-name", "zzclawterm_app", "main.rs",
                            "-C", "debuginfo=2", "-o", str(executable)],
                           cwd=source, env=environment, check=True, capture_output=True)
            subprocess.run([str(executable), "--zzclawterm-diagnostic-self-test", str(source / "reports")],
                           cwd=source, check=True, capture_output=True, timeout=60)
            reports = list((source / "reports").glob("panic-*.log"))
            self.assertEqual(len(reports), 1)
            report = reports[0].read_text(encoding="utf-8")
            self.assertIn("Diagnostic-Build: test-1065", report)
            self.assertIn("save_requested: count=1 first=1 last=1", report)
            self.assertLess(report.index("Diagnostic-Stages"), report.index("Backtrace:"))
            self.assertIn("diagnostic_build::symbol_probe", report)
            if sys.platform == "win32":
                # Exercise the same relocation gate used for the deliverable.
                relocated_report = package_diagnostic.verify_symbols(
                    executable, executable.with_suffix(".pdb"), source, "test-1065")
                self.assertIn("zzclawterm_app::diagnostic_build::symbol_probe", relocated_report)
                self.assertTrue(executable.with_suffix(".pdb").is_file())


if __name__ == "__main__":
    unittest.main()
