#!/usr/bin/env python3
"""Reject new violations of ZzClawTerm's crate and runtime architecture rules."""

from __future__ import annotations

import json
import re
import sys
import tomllib
from collections import Counter
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
ALLOWLIST_PATH = ROOT / "scripts" / "ci" / "architecture_allowlist.json"
RUST_FILES = tuple((ROOT / "crates").glob("*/src/**/*.rs"))


def relative(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def matching_counts(pattern: re.Pattern[str], files: tuple[Path, ...]) -> Counter[str]:
    counts: Counter[str] = Counter()
    for path in files:
        text = path.read_text(encoding="utf-8")
        count = len(pattern.findall(text))
        if count:
            counts[relative(path)] = count
    return counts


def load_allowlist() -> dict[str, list[dict[str, object]]]:
    document = json.loads(ALLOWLIST_PATH.read_text(encoding="utf-8"))
    if not isinstance(document, dict):
        raise ValueError("architecture allowlist root must be an object")
    for category, entries in document.items():
        if not isinstance(entries, list):
            raise ValueError(f"allowlist category {category!r} must be a list")
        seen: set[str] = set()
        for entry in entries:
            path = entry.get("path")
            reason = entry.get("reason")
            maximum = entry.get("max_count")
            if not isinstance(path, str) or not path or path in seen:
                raise ValueError(f"{category}: every path must be unique and non-empty")
            if not isinstance(reason, str) or not reason.strip():
                raise ValueError(f"{category}: {path} must explain why it is allowed")
            if not isinstance(maximum, int) or maximum < 1:
                raise ValueError(f"{category}: {path} max_count must be a positive integer")
            seen.add(path)
    return document


def check_budget(
    category: str,
    actual: Counter[str],
    allowlist: dict[str, list[dict[str, object]]],
) -> list[str]:
    errors: list[str] = []
    entries = {entry["path"]: entry for entry in allowlist.get(category, [])}
    for path, count in actual.items():
        entry = entries.get(path)
        if entry is None:
            errors.append(f"{category}: unapproved occurrence in {path} ({count})")
        elif count > entry["max_count"]:
            errors.append(
                f"{category}: {path} has {count}, exceeding baseline {entry['max_count']}"
            )
    for path in entries.keys() - actual.keys():
        errors.append(f"{category}: stale allowlist entry for {path}")
    return errors


PRESENTATION_DEPENDENCIES = {
    "zzclawterm-remote-monitor-gpui": {"zzclawterm-remote-ops"},
    "zzclawterm-file-browser-gpui": {"zzclawterm-files", "zzclawterm-preview"},
    "zzclawterm-ai-gpui": {"zzclawterm-mcp-protocol"},
    "zzclawterm-notes-gpui": set(),
    "zzclawterm-connections-gpui": set(),
}
PRESENTATION_BASE = {"zzclawterm-core", "zzclawterm-ui", "zzclawterm-i18n"}


def dependency_errors() -> list[str]:
    errors: list[str] = []
    dependency = re.compile(r"(?m)^\s*(gpui|gpui_platform|gpui-kit)\s*=")
    low_level = (
        "zzclawterm-ai-client",
        "zzclawterm-agent-client",
        "zzclawterm-mcp-host",
        "zzclawterm-cloud-storage",
        "zzclawterm-updater",
        "zzclawterm-preview",
        "zzclawterm-translation-client",
        "zzclawterm-core",
        "zzclawterm-i18n",
        "zzclawterm-completion-runtime",
        "zzclawterm-automation-runtime",
        "zzclawterm-android",
        "zzclawterm-x11",
        "zzclawterm-mosh", "zzclawterm-et",
        "zzclawterm-transport",
        "zzclawterm-files",
        "zzclawterm-recording",
        "zzclawterm-remote-ops",
        "zzclawterm-terminal",
        "zzclawterm-terminal-runtime",
        "zzclawterm-store",
        "zzclawterm-sync",
        "zzclawterm-remote-desktop",
        "zzclawterm-plugin-api",
        "zzclawterm-plugin-host",
    )
    for crate in low_level:
        manifest = ROOT / "crates" / crate / "Cargo.toml"
        if dependency.search(manifest.read_text(encoding="utf-8")):
            errors.append(f"crate_boundary: {crate} must remain independent of GPUI")
    desktop_manifest = (ROOT / "crates" / "zzclawterm-desktop" / "Cargo.toml").read_text(
        encoding="utf-8"
    )
    if re.search(r"(?m)^\s*(gpui-kit|gpui_component)\s*=", desktop_manifest):
        errors.append("crate_boundary: zzclawterm-desktop must use zzclawterm-ui wrappers")
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    workspace_dependencies = workspace["workspace"]["dependencies"]
    for crate, forbidden in (
        ("zzclawterm-mosh", set()),
        ("zzclawterm-et", set()),
        ("zzclawterm-executor", set()),
        ("zzclawterm-i18n", set()),
        ("zzclawterm-completion-runtime", set()),
        ("zzclawterm-automation-runtime", set()),
        ("zzclawterm-android", set()),
        ("zzclawterm-x11", set()),
        ("zzclawterm-browser", set()),
        ("zzclawterm-ai-client", set()),
        ("zzclawterm-agent-client", set()),
        ("zzclawterm-mcp-host", set()),
        ("zzclawterm-cloud-storage", set()),
        ("zzclawterm-updater", set()),
        ("zzclawterm-preview", set()),
        ("zzclawterm-translation-client", set()),
        ("zzclawterm-terminal-runtime", set()),
        ("zzclawterm-terminal", {"zzclawterm-terminal-runtime"}),
        ("zzclawterm-core", {"zzclawterm-completion-runtime", "zzclawterm-automation-runtime", "zzclawterm-terminal-runtime", "zzclawterm-sync", "zzclawterm-store", "zzclawterm-desktop", "zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops", "zzclawterm-transport"}),
        ("zzclawterm-transport", {"zzclawterm-terminal-runtime", "zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui"}),
        ("zzclawterm-files", {"zzclawterm-terminal-runtime", "zzclawterm-recording", "zzclawterm-remote-ops", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui"}),
        ("zzclawterm-remote-ops", {"zzclawterm-terminal-runtime", "zzclawterm-files", "zzclawterm-recording", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui"}),
        ("zzclawterm-recording", {"zzclawterm-terminal-runtime", "zzclawterm-files", "zzclawterm-remote-ops", "zzclawterm-transport", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-ui"}),
        ("zzclawterm-sync", {
            "zzclawterm-store", "zzclawterm-desktop", "zzclawterm-transport", "zzclawterm-ui",
            "reqwest", "zed-reqwest", "hyper", "ureq", "isahc", "surf",
            "redb", "rusqlite", "sqlx", "tokio",
        }),
        ("zzclawterm-plugin-api", {
            "zzclawterm-core", "zzclawterm-desktop", "zzclawterm-store", "zzclawterm-transport",
            "zzclawterm-plugin-host", "zzclawterm-ui", "zzclawterm-terminal-gpui",
            "zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops",
        }),
        ("zzclawterm-plugin-host", {"zzclawterm-desktop", "zzclawterm-transport", "zzclawterm-ui", "zzclawterm-terminal-gpui", "zzclawterm-files", "zzclawterm-recording", "zzclawterm-remote-ops"}),
    ):
        document = tomllib.loads((ROOT / "crates" / crate / "Cargo.toml").read_text(encoding="utf-8"))
        for package in dependency_packages(document, workspace_dependencies):
            wrong_sync_direction = (
                crate == "zzclawterm-sync"
                and package.startswith("zzclawterm-")
                and package != "zzclawterm-core"
            )
            wrong_adapter_direction = (
                crate in {"zzclawterm-completion-runtime", "zzclawterm-automation-runtime", "zzclawterm-android", "zzclawterm-x11", "zzclawterm-browser", "zzclawterm-agent-client", "zzclawterm-ai-client", "zzclawterm-cloud-storage", "zzclawterm-updater", "zzclawterm-preview", "zzclawterm-translation-client"}
                and package.startswith("zzclawterm-")
                and package != "zzclawterm-core"
                # Shared Android/X11/Browser wire contracts live in the independent
                # helper repository, not in this application's workspace.
                and not (crate in {"zzclawterm-android", "zzclawterm-x11", "zzclawterm-browser"} and package == "zzclawterm-native-protocol")
            )
            wrong_mcp_direction = (
                crate == "zzclawterm-mcp-host"
                and package.startswith("zzclawterm-")
                and package not in {"zzclawterm-core", "zzclawterm-mcp-protocol"}
            )
            wrong_terminal_runtime_direction = (
                crate == "zzclawterm-terminal-runtime"
                and package.startswith("zzclawterm-")
                and package not in {"zzclawterm-core", "zzclawterm-terminal", "zzclawterm-transport", "zzclawterm-recording"}
            )
            wrong_leaf_direction = crate in {"zzclawterm-i18n", "zzclawterm-executor", "zzclawterm-mosh", "zzclawterm-et"} and package.startswith("zzclawterm-")
            if wrong_leaf_direction or wrong_terminal_runtime_direction or wrong_mcp_direction or wrong_sync_direction or wrong_adapter_direction or package in forbidden or package == "gpui" or package.startswith("gpui-"):
                errors.append(f"crate_boundary: {crate} must not depend on {package}")
    host_tools = tomllib.loads(
        (ROOT / "crates/zzclawterm-host-tools-gpui/Cargo.toml").read_text(encoding="utf-8")
    )
    for package in dependency_packages(host_tools, workspace_dependencies):
        if (package.startswith("zzclawterm-") and package not in {
            "zzclawterm-core", "zzclawterm-executor", "zzclawterm-i18n", "zzclawterm-remote-ops", "zzclawterm-ui"
        }) or (package.startswith("gpui-") and package != "gpui-platform"):
            errors.append(f"crate_boundary: zzclawterm-host-tools-gpui must not depend on {package}")
    terminal_presentation = tomllib.loads(
        (ROOT / "crates/zzclawterm-terminal-gpui/Cargo.toml").read_text(encoding="utf-8")
    )
    for package in dependency_packages(terminal_presentation, workspace_dependencies):
        if package.startswith("zzclawterm-") and package not in {
            "zzclawterm-core", "zzclawterm-terminal", "zzclawterm-ui"
        }:
            errors.append(f"crate_boundary: zzclawterm-terminal-gpui must not depend on {package}")
    for crate, extra in PRESENTATION_DEPENDENCIES.items():
        manifest = ROOT / "crates" / crate / "Cargo.toml"
        if not manifest.exists():
            continue
        document = tomllib.loads(manifest.read_text(encoding="utf-8"))
        for package in dependency_packages(document, workspace_dependencies):
            if (package.startswith("zzclawterm-") and package not in PRESENTATION_BASE | extra) or (
                package.startswith("gpui-") and package != "gpui-platform"
            ):
                errors.append(f"crate_boundary: {crate} must not depend on {package}")
    for manifest in (ROOT / "crates").glob("*/Cargo.toml"):
        crate = manifest.parent.name
        if crate.endswith("-helper"):
            continue
        document = tomllib.loads(manifest.read_text(encoding="utf-8"))
        for package in dependency_packages(document, workspace_dependencies):
            if package in {"ffmpeg-next", "ffmpeg-sys-next", "openh264", "openh264-sys2"}:
                errors.append(f"decoder_isolation: {crate} must not link {package}")
    return errors


def dependency_packages(document: dict, workspace_dependencies: dict):
    """Resolve aliases in ordinary, build, dev and target-specific dependencies."""
    for name, value in document.items():
        if name in ("dependencies", "dev-dependencies", "build-dependencies"):
            for alias, specification in value.items():
                if isinstance(specification, dict) and specification.get("workspace"):
                    specification = workspace_dependencies.get(alias, specification)
                package = specification.get("package", alias) if isinstance(specification, dict) else alias
                yield package.replace("_", "-")
        elif isinstance(value, dict):
            yield from dependency_packages(value, workspace_dependencies)


def sync_classification_errors() -> list[str]:
    """Require a deliberate sync policy when a persisted model gains a field."""
    core = ROOT / "crates" / "zzclawterm-core" / "src"
    catalog = json.loads((core / "sync_schema" / "fields.json").read_text(encoding="utf-8"))
    errors: list[str] = []
    for model, entry in catalog.items():
        source = (core / entry["source"]).read_text(encoding="utf-8")
        declaration = re.search(r"(?:pub(?:\([^)]*\))? )?(?:struct|enum) " + re.escape(model) + r"\s*\{", source)
        if declaration is None:
            errors.append(f"sync_schema: classification refers to missing model {model}")
            continue
        start = end = declaration.end()
        depth = 1
        while depth and end < len(source):
            depth += (source[end] == "{") - (source[end] == "}")
            end += 1
        fields = set(re.findall(r"^\s+(?:pub )?(\w+)\s*:", source[start:end - 1], re.MULTILINE))
        policies = entry["fields"]
        for field in fields - policies.keys():
            errors.append(f"sync_schema: {model}.{field} needs explicit field classification")
        for field in policies.keys() - fields:
            errors.append(f"sync_schema: stale classification for {model}.{field}")
        for field, policy in policies.items():
            if policy not in {"identity", "local", "secret", "split", "unsupported"} and not re.fullmatch(r"(?:portable|conditional):[a-z_]+", policy):
                errors.append(f"sync_schema: invalid policy for {model}.{field}")
    return errors


def main() -> int:
    try:
        allowlist = load_allowlist()
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"architecture check configuration error: {error}", file=sys.stderr)
        return 2

    errors: list[str] = []
    path_declarations = matching_counts(re.compile(r"#\s*\[\s*path\s*="), RUST_FILES)
    for path, count in path_declarations.items():
        errors.append(f"module_tree: #[path] is forbidden in {path} ({count})")

    wildcard_imports = matching_counts(re.compile(r"\buse\s+super::\*\s*;"), RUST_FILES)
    errors.extend(check_budget("wildcard_super_import", wildcard_imports, allowlist))

    feature_files = tuple(
        path
        for path in RUST_FILES
        if relative(path).startswith("crates/zzclawterm-desktop/src/features/")
    )
    thread_spawns = matching_counts(
        re.compile(r"\b(?:std::thread|thread)::spawn\s*\("), feature_files
    )
    errors.extend(check_budget("desktop_feature_thread_spawn", thread_spawns, allowlist))

    desktop_files = tuple(
        path
        for path in RUST_FILES
        if relative(path).startswith("crates/zzclawterm-desktop/src/")
    )
    thread_builders = matching_counts(
        re.compile(r"\b(?:std::)?thread::Builder::new\s*\(\s*\)"), desktop_files
    )
    errors.extend(check_budget("desktop_thread_builder", thread_builders, allowlist))

    runtime_files = tuple(
        path for path in RUST_FILES
        if relative(path).startswith("crates/zzclawterm-terminal-runtime/src/")
    )
    runtime_thread_builders = matching_counts(
        re.compile(r"\b(?:std::)?thread::Builder::new\s*\(\s*\)"), runtime_files
    )
    errors.extend(check_budget("terminal_runtime_thread_builder", runtime_thread_builders, allowlist))

    # The hex byte grid owns its cell geometry. Ordinary UI follows the window rem.
    ui_crates = {"zzclawterm-ui", "zzclawterm-desktop", "zzclawterm-host-tools-gpui", *PRESENTATION_DEPENDENCIES}
    ui_files = tuple(
        path for path in RUST_FILES
        if path.relative_to(ROOT / "crates").parts[0] in ui_crates
        and "tests" not in path.parts
        and path.stem != "tests" and not path.stem.endswith("_tests")
        and relative(path) != "crates/zzclawterm-ui/src/hex_editor/view.rs"
    )
    fixed_sizes = matching_counts(
        re.compile(r"\.text_size\s*\(\s*(?:gpui::)?px\s*\(\s*\d"), ui_files
    )
    for path, count in fixed_sizes.items():
        errors.append(f"typography: use zzclawterm_ui::typography instead of fixed pixels in {path} ({count})")

    raw_scrolls = matching_counts(
        re.compile(r"\.overflow_(?:x_|y_)?scroll\s*\(\s*\)"), RUST_FILES
    )
    errors.extend(check_budget("raw_scroll_container", raw_scrolls, allowlist))
    errors.extend(dependency_errors())
    errors.extend(sync_classification_errors())

    if errors:
        print("Architecture check failed:", file=sys.stderr)
        for error in sorted(errors):
            print(f"- {error}", file=sys.stderr)
        return 1
    print("Architecture check passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
