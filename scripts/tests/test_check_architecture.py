"""Keep crate boundaries effective for aliases and platform dependencies."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts.ci import check_architecture


class PluginDependencyTests(unittest.TestCase):
    def check_dependencies(self, sdk, host, overrides=None):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "Cargo.toml").write_text(
                '[workspace.dependencies]\nhidden-transport = { package = "zzclawterm-transport", version = "1" }\n',
                encoding="utf-8",
            )
            crates = (
                "zzclawterm-executor", "zzclawterm-host-tools-gpui",
                "zzclawterm-terminal-gpui", "zzclawterm-terminal-runtime",
                "zzclawterm-i18n", "zzclawterm-completion-runtime", "zzclawterm-automation-runtime",
                "zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops",
                "zzclawterm-core", "zzclawterm-android", "zzclawterm-x11", "zzclawterm-browser", "zzclawterm-mosh", "zzclawterm-et",
                "zzclawterm-transport", "zzclawterm-terminal", "zzclawterm-store", "zzclawterm-sync",
                "zzclawterm-remote-desktop", "zzclawterm-desktop", "zzclawterm-plugin-api", "zzclawterm-plugin-host",
                "zzclawterm-mcp-host", "zzclawterm-agent-client",
                "zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client",
            )
            crates = (*crates, *check_architecture.PRESENTATION_DEPENDENCIES)
            for crate in crates:
                directory = root / "crates" / crate
                directory.mkdir(parents=True)
                document = sdk if crate == "zzclawterm-plugin-api" else host if crate == "zzclawterm-plugin-host" else ""
                document = (overrides or {}).get(crate, document)
                (directory / "Cargo.toml").write_text(document, encoding="utf-8")
            with patch.object(check_architecture, "ROOT", root):
                return check_architecture.dependency_errors()

    def test_feature_presentations_reject_runtime_and_cross_feature_dependencies(self):
        forbidden = {"zzclawterm-desktop", "zzclawterm-store", "zzclawterm-transport", "gpui-kit", "gpui-base"}
        for source, extra in check_architecture.PRESENTATION_DEPENDENCIES.items():
            allowed = check_architecture.PRESENTATION_BASE | extra | {"gpui", "gpui-platform"}
            targets = allowed | forbidden | set(check_architecture.PRESENTATION_DEPENDENCIES)
            for target in sorted(targets):
                for section in ["dependencies", "dev-dependencies", "build-dependencies", "target.'cfg(windows)'.dev-dependencies"]:
                    with self.subTest(source=source, target=target, section=section):
                        errors = self.check_dependencies("", "", {source:
                            f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                        self.assertEqual(errors, [] if target in allowed else [
                            f"crate_boundary: {source} must not depend on {target}"])

    def test_executor_and_host_tools_boundaries_include_aliases_and_test_dependencies(self):
        allowed_host_tools = {"zzclawterm-core", "zzclawterm-executor", "zzclawterm-i18n", "zzclawterm-remote-ops", "zzclawterm-ui", "gpui", "gpui-platform"}
        packages = allowed_host_tools | {"zzclawterm-desktop", "zzclawterm-store", "zzclawterm-transport", "gpui-kit", "gpui-component", "gpui-base"}
        for source in ["zzclawterm-executor", "zzclawterm-host-tools-gpui"]:
            for target in sorted(packages):
                for section in ["dependencies", "dev-dependencies", "build-dependencies", "target.'cfg(windows)'.dev-dependencies"]:
                    with self.subTest(source=source, target=target, section=section):
                        errors = self.check_dependencies("", "", {source:
                            f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                        allowed = source == "zzclawterm-host-tools-gpui" and target in allowed_host_tools
                        self.assertEqual(errors, [] if allowed else [f"crate_boundary: {source} must not depend on {target}"])
            self.assertEqual(self.check_dependencies("", "", {source:
                '[dev-dependencies]\nhidden-transport.workspace = true\n'}),
                [f"crate_boundary: {source} must not depend on zzclawterm-transport"])

    def test_catalog_and_runtime_dependencies_include_aliased_dev_and_target_entries(self):
        runtimes = {"zzclawterm-completion-runtime", "zzclawterm-automation-runtime"}
        for source in ["zzclawterm-i18n", "zzclawterm-mosh", "zzclawterm-et", *sorted(runtimes)]:
            for target in ["zzclawterm-core", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui", "zzclawterm-i18n", *sorted(runtimes), "gpui_platform"]:
                for section in ["dependencies", "dev-dependencies", "build-dependencies", "target.'cfg(windows)'.dev-dependencies"]:
                    with self.subTest(source=source, target=target, section=section):
                        errors = self.check_dependencies("", "", {source:
                            f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                        allowed = source in runtimes and target == "zzclawterm-core"
                        expected = [] if allowed else [f"crate_boundary: {source} must not depend on {target.replace('_', '-')}" ]
                        self.assertEqual(errors, expected)
            self.assertEqual(self.check_dependencies("", "", {source:
                '[dev-dependencies]\nhidden-transport.workspace = true\n'}),
                [f"crate_boundary: {source} must not depend on zzclawterm-transport"])

        for runtime in sorted(runtimes):
            self.assertEqual(self.check_dependencies("", "", {"zzclawterm-core":
                f'[dev-dependencies]\nhidden = {{ package = "{runtime}", version = "1" }}\n'}),
                [f"crate_boundary: zzclawterm-core must not depend on {runtime}"])

    def test_terminal_runtime_accepts_only_its_four_workspace_dependencies(self):
        allowed = {"zzclawterm-core", "zzclawterm-terminal", "zzclawterm-transport", "zzclawterm-recording"}
        for package in sorted(allowed | {"zzclawterm-desktop", "zzclawterm-terminal-gpui", "zzclawterm-ui", "zzclawterm-store", "zzclawterm-files", "gpui-platform"}):
            for section in ["dependencies", "dev-dependencies", "build-dependencies", "target.'cfg(windows)'.dev-dependencies"]:
                with self.subTest(package=package, section=section):
                    errors = self.check_dependencies("", "", {"zzclawterm-terminal-runtime":
                        f'[{section}]\nhidden = {{ package = "{package}", version = "1" }}\n'})
                    self.assertEqual(errors, [] if package in allowed else [
                        f"crate_boundary: zzclawterm-terminal-runtime must not depend on {package}"])

    def test_terminal_runtime_never_becomes_a_lower_level_dependency(self):
        for crate in ["zzclawterm-core", "zzclawterm-terminal", "zzclawterm-transport", "zzclawterm-recording", "zzclawterm-files", "zzclawterm-remote-ops"]:
            with self.subTest(crate=crate):
                errors = self.check_dependencies("", "", {crate:
                    '[dev-dependencies]\nhidden = { package = "zzclawterm-terminal-runtime", version = "1" }\n'})
                self.assertEqual(errors, [f"crate_boundary: {crate} must not depend on zzclawterm-terminal-runtime"])

    def test_guest_and_host_keep_their_allowed_dependencies(self):
        self.assertEqual(self.check_dependencies(
            '[dependencies]\nwit-bindgen = "0.49"\n',
            '[dependencies]\nzzclawterm-core = "1"\nzzclawterm-store = "1"\nwasmtime = "39"\n',
        ), [])

    def test_workspace_alias_cannot_hide_sdk_transport_dependency(self):
        errors = self.check_dependencies('[dependencies]\nhidden-transport.workspace = true\n', "")
        self.assertEqual(errors, ["crate_boundary: zzclawterm-plugin-api must not depend on zzclawterm-transport"])

    def test_target_and_build_aliases_cannot_hide_presentation_dependencies(self):
        errors = self.check_dependencies(
            '[target.\'cfg(windows)\'.dev-dependencies]\npresentation = { package = "gpui-base", version = "1" }\n',
            '[build-dependencies]\nshell = { package = "zzclawterm-desktop", version = "1" }\n',
        )
        self.assertCountEqual(errors, [
            "crate_boundary: zzclawterm-plugin-api must not depend on gpui-base",
            "crate_boundary: zzclawterm-plugin-host must not depend on zzclawterm-desktop",
        ])

    def test_transport_cannot_depend_on_business_crates_even_through_aliases(self):
        for crate in ["zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops"]:
            with self.subTest(crate=crate):
                errors = self.check_dependencies("", "", {"zzclawterm-transport":
                    f'[target.\'cfg(windows)\'.dev-dependencies]\nhidden = {{ package = "{crate}", version = "1" }}\n'})
                self.assertEqual(errors, [f"crate_boundary: zzclawterm-transport must not depend on {crate}"])

    def test_business_crates_remain_independent_and_recording_needs_no_transport(self):
        for source, target in [("zzclawterm-files", "zzclawterm-remote-ops"),
                               ("zzclawterm-remote-ops", "zzclawterm-recording"),
                               ("zzclawterm-recording", "zzclawterm-transport")]:
            with self.subTest(source=source, target=target):
                errors = self.check_dependencies("", "", {source:
                    f'[dependencies]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                self.assertEqual(errors, [f"crate_boundary: {source} must not depend on {target}"])

    def test_native_adapters_accept_core_and_network_dependencies(self):
        for crate in ["zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"]:
            with self.subTest(crate=crate):
                self.assertEqual(self.check_dependencies("", "", {crate:
                    '[dependencies]\nzzclawterm-core = "1"\nreqwest = "0.13"\ntokio = "1"\n'}), [])

    def test_native_adapters_accept_external_wire_contract_but_reject_application_dependencies(self):
        allowed = {"zzclawterm-core", "zzclawterm-native-protocol"}
        for source in ["zzclawterm-android", "zzclawterm-x11", "zzclawterm-browser"]:
            self.check_native_wire_dependencies(source, allowed)

        self.assertEqual(self.check_dependencies("", "", {"zzclawterm-ai-client":
            '[dependencies]\nhidden = { package = "zzclawterm-native-protocol", version = "1" }\n'}),
            ["crate_boundary: zzclawterm-ai-client must not depend on zzclawterm-native-protocol"])

    def check_native_wire_dependencies(self, source, allowed):
        for target in sorted(allowed | {"zzclawterm-desktop", "zzclawterm-transport", "zzclawterm-files",
                                       "zzclawterm-store", "zzclawterm-ui", "gpui-platform"}):
            for section in ["dependencies", "dev-dependencies", "build-dependencies",
                            "target.'cfg(windows)'.dependencies",
                            "target.'cfg(windows)'.dev-dependencies",
                            "target.'cfg(windows)'.build-dependencies"]:
                with self.subTest(source=source, target=target, section=section):
                    errors = self.check_dependencies("", "", {source:
                        f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                    self.assertEqual(errors, [] if target in allowed else [
                        f"crate_boundary: {source} must not depend on {target}"])

    def test_native_adapters_reject_all_other_project_crates_in_every_dependency_category(self):
        for source in ["zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"]:
            for target in ["zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui",
                           "zzclawterm-transport", "zzclawterm-files", "zzclawterm-sync",
                           "zzclawterm-recording", "zzclawterm-remote-ops",
                           *[crate for crate in ["zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"]
                             if crate != source]]:
                for section in ["dependencies", "dev-dependencies", "build-dependencies",
                                "target.'cfg(windows)'.dependencies",
                                "target.'cfg(windows)'.dev-dependencies",
                                "target.'cfg(windows)'.build-dependencies"]:
                    with self.subTest(source=source, target=target, section=section):
                        errors = self.check_dependencies("", "", {source:
                            f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                        self.assertEqual(errors, [f"crate_boundary: {source} must not depend on {target}"])

    def test_workspace_alias_cannot_hide_native_adapter_transport_dependency(self):
        for crate in ["zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"]:
            with self.subTest(crate=crate):
                errors = self.check_dependencies("", "", {crate:
                    '[dev-dependencies]\nhidden-transport.workspace = true\n'})
                self.assertEqual(errors, [f"crate_boundary: {crate} must not depend on zzclawterm-transport"])

    def test_native_adapters_reject_aliased_gpui_platform_and_components(self):
        for crate in ["zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"]:
            for package in ["gpui", "gpui_platform", "gpui-kit", "gpui-base"]:
                with self.subTest(crate=crate, package=package):
                    errors = self.check_dependencies("", "", {crate:
                        f'[target.\'cfg(windows)\'.dev-dependencies]\nhidden = {{ package = "{package}", version = "1" }}\n'})
                    normalized = package.replace("_", "-")
                    self.assertEqual(errors, [f"crate_boundary: {crate} must not depend on {normalized}"])

    def test_agent_and_mcp_adapters_enforce_dependencies_in_all_categories(self):
        sections = ["dependencies", "dev-dependencies", "build-dependencies",
                    "target.'cfg(windows)'.dependencies", "target.'cfg(windows)'.dev-dependencies",
                    "target.'cfg(windows)'.build-dependencies"]
        for source in ["zzclawterm-agent-client", "zzclawterm-mcp-host"]:
            allowed = {"zzclawterm-core"}
            if source == "zzclawterm-mcp-host":
                allowed.add("zzclawterm-mcp-protocol")
            for target in ["zzclawterm-core", "zzclawterm-mcp-protocol", "zzclawterm-agent-client",
                           "zzclawterm-mcp-host", "zzclawterm-ai-client", "zzclawterm-desktop",
                           "zzclawterm-store", "zzclawterm-transport", "zzclawterm-files",
                           "gpui", "gpui_platform", "gpui-kit"]:
                if source == target:
                    continue
                for section in sections:
                    with self.subTest(source=source, target=target, section=section):
                        errors = self.check_dependencies("", "", {source:
                            f'[{section}]\nhidden = {{ package = "{target}", version = "1" }}\n'})
                        expected = [] if target in allowed else [f"crate_boundary: {source} must not depend on {target.replace('_', '-')}" ]
                        self.assertEqual(errors, expected)
            self.assertEqual(self.check_dependencies("", "", {source:
                '[dev-dependencies]\nhidden-transport.workspace = true\n'}),
                [f"crate_boundary: {source} must not depend on zzclawterm-transport"])


    def test_terminal_presentation_accepts_ui_but_rejects_reverse_dependencies(self):
        for section in ["dependencies", "dev-dependencies", "build-dependencies",
                        "target.'cfg(windows)'.dependencies", "target.'cfg(windows)'.dev-dependencies",
                        "target.'cfg(windows)'.build-dependencies"]:
            for package in ["zzclawterm-desktop", "zzclawterm-store", "zzclawterm-files",
                            "zzclawterm-core", "zzclawterm-terminal", "zzclawterm-ui", "gpui"]:
                with self.subTest(section=section, package=package):
                    errors = self.check_dependencies("", "", {"zzclawterm-terminal-gpui":
                        f'[{section}]\nhidden = {{ package = "{package}", version = "1" }}\n'})
                    expected = [f"crate_boundary: zzclawterm-terminal-gpui must not depend on {package}"] if package in {"zzclawterm-desktop", "zzclawterm-store", "zzclawterm-files"} else []
                    self.assertEqual(errors, expected)
        self.assertEqual(self.check_dependencies("", "", {"zzclawterm-terminal-gpui":
            '[dev-dependencies]\nhidden-transport.workspace = true\n'}),
            ["crate_boundary: zzclawterm-terminal-gpui must not depend on zzclawterm-transport"])


if __name__ == "__main__":
    unittest.main()
