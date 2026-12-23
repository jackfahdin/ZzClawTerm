"""Stage and publish verified ZzClawTerm GitHub Releases."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import tempfile

import artifact_catalog
import generate_release_metadata
import package_native
import release_notes
from release_io import gh, release
from release_receipt import api, tag_sha
import verify_release_metadata


def compare_versions(left: str, right: str) -> int:
    a, b = package_native.parse_version(left), package_native.parse_version(right)
    core_a, core_b = tuple(int(a[x]) for x in ("major", "minor", "patch")), tuple(int(b[x]) for x in ("major", "minor", "patch"))
    if core_a != core_b:
        return (core_a > core_b) - (core_a < core_b)
    pre_a, pre_b = a["pre"], b["pre"]
    if pre_a is None or pre_b is None:
        return (pre_a is None) - (pre_b is None)
    for x, y in zip(pre_a.split("."), pre_b.split(".")):
        if x == y:
            continue
        if x.isdigit() and y.isdigit():
            return (int(x) > int(y)) - (int(x) < int(y))
        if x.isdigit() != y.isdigit():
            return -1 if x.isdigit() else 1
        return (x > y) - (x < y)
    return (len(pre_a.split(".")) > len(pre_b.split("."))) - (len(pre_a.split(".")) < len(pre_b.split(".")))


def checksums(directory: Path) -> dict[str, str]:
    result = {}
    for line in (directory / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        if len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest) or Path(name).name != name or "/" in name or "\\" in name or name in result:
            raise ValueError("invalid or duplicate checksum entry")
        if artifact_catalog.sha256(directory / name) != digest:
            raise ValueError(f"checksum mismatch: {name}")
        result[name] = digest
    return result


def validate_candidate(directory: Path, version: str) -> None:
    actual = checksums(directory)
    if set(actual) != artifact_catalog.expected(version, include_focal=True):
        raise ValueError("candidate checksum inventory is incomplete or unexpected")
    updater = json.loads((directory / "latest.json").read_text(encoding="utf-8"))
    artifacts = generate_release_metadata.updater_artifacts(version, include_focal=True)
    if set(updater["platforms"]) != set(artifacts):
        raise ValueError("candidate updater inventory is incomplete or unexpected")
    for platform, template in artifacts.items():
        size = updater["platforms"][platform].get("size")
        if (type(size) is not int or not 0 < size <= 1024**3
                or size != (directory / template.format(version=version)).stat().st_size):
            raise ValueError(f"updater size mismatch: {platform}")
    expected = set(actual) | {"SHA256SUMS", "latest.json", "downloads.json"}
    if {path.name for path in directory.iterdir()} != expected:
        raise ValueError("candidate directory has missing or unexpected files")
    verify_release_metadata.verify(directory, version=version, tag=f"v{version}",
                                   base_url=generate_release_metadata.GITHUB_DOWNLOADS, check_assets=False)
    downloads = json.loads((directory / "downloads.json").read_text(encoding="utf-8"))
    for platform, template in generate_release_metadata.download_artifacts(version).items():
        if downloads["platforms"][platform]["sha256"] != actual[template.format(version=version)]:
            raise ValueError("download manifest does not match candidate checksums")


def verify_notes(directory: Path, body: str) -> None:
    for name in ("latest.json", "downloads.json"):
        notes = json.loads((directory / name).read_text(encoding="utf-8")).get("notes")
        if not isinstance(notes, str) or notes.strip().splitlines() != body.strip().splitlines():
            raise ValueError(f"{name} release notes differ from GitHub; rebuild the candidate")


def ensure_draft(version: str, source_sha: str) -> None:
    """A pushed tag needs no pre-created release. Keep any curated notes intact."""
    tag = f"v{version}"
    preview = bool(package_native.parse_version(version)["pre"])
    if tag_sha(tag) != source_sha:
        raise ValueError("release tag does not match the checkout")
    check_progression(version)
    tags = api("releases?per_page=100", "--paginate", "--jq", ".[].tag_name").splitlines()
    if tag not in tags:
        with tempfile.TemporaryDirectory() as folder:
            notes = Path(folder) / "notes.md"
            notes.write_text(release_notes.formal(tag), encoding="utf-8")
            gh("release", "create", tag, "--verify-tag", "--draft", "--title", tag,
               "--notes-file", str(notes), f"--prerelease={str(preview).lower()}")
    info = release(tag)
    if not info["isDraft"] or info["isPrerelease"] != preview or not info["body"].strip():
        raise ValueError("expected a populated draft in the matching release channel")


def stage_github(directory: Path, version: str) -> None:
    validate_candidate(directory, version)
    tag = f"v{version}"
    info = release(tag)
    if info["tagName"] != tag or info["isPrerelease"] != bool(package_native.parse_version(version)["pre"]) or not info["body"].strip():
        raise ValueError("expected a populated matching release")
    verify_notes(directory, info["body"])
    expected = {path.name for path in directory.iterdir()}
    existing_names = {item["name"] for item in info["assets"]}
    if existing_names - expected:
        raise ValueError("release contains unexpected assets")
    with tempfile.TemporaryDirectory() as folder:
        for path in sorted(directory.iterdir()):
            if path.name not in existing_names:
                if not info["isDraft"]:
                    raise ValueError("published release is missing candidate assets")
                gh("release", "upload", tag, str(path))
            gh("release", "download", tag, "--pattern", path.name, "--dir", folder, "--clobber")
            if artifact_catalog.sha256(Path(folder) / path.name) != artifact_catalog.sha256(path):
                raise ValueError(f"GitHub asset readback differs: {path.name}")


def check_progression(version: str) -> None:
    # Recheck under the channel lock: another run may have published while we built.
    preview = bool(package_native.parse_version(version)["pre"])
    published = api("releases?per_page=100", "--paginate", "--jq",
                    '.[] | select(.draft == false) | [.tag_name, .prerelease] | @tsv')
    for line in published.splitlines():
        tag, prerelease = line.split("\t")
        if not tag.startswith("v") or prerelease != str(preview).lower():
            continue
        current = tag[1:]
        if not package_native.SEMVER.fullmatch(current):
            continue
        if compare_versions(version, current) <= 0:
            raise ValueError(f"refusing to replace {tag} with an older or equivalent version")


def commit(directory: Path, version: str, source_sha: str) -> None:
    validate_candidate(directory, version)
    tag = f"v{version}"
    preview = bool(package_native.parse_version(version)["pre"])
    info = release(tag)
    if info["tagName"] != tag or info["isPrerelease"] != preview or not info["body"].strip():
        raise ValueError("release metadata does not match candidate")
    verify_notes(directory, info["body"])
    if {item["name"] for item in info["assets"]} != {p.name for p in directory.iterdir()}:
        raise ValueError("GitHub release assets changed after staging")
    if info["isDraft"]:
        check_progression(version)
    if tag_sha(tag) != source_sha:
        raise ValueError("formal tag changed after preflight")
    if info["isDraft"]:
        gh("release", "edit", tag, "--draft=false",
           f"--prerelease={str(preview).lower()}", f"--latest={str(not preview).lower()}")
    published = release(tag)
    if published["isDraft"] or published["isPrerelease"] != preview:
        raise RuntimeError("GitHub release is not public in its expected channel")
    if not preview and api("releases/latest", "--jq", ".tag_name").strip() != tag:
        raise RuntimeError("GitHub Latest does not point at the verified release")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("ensure-draft", "stage-github", "commit"))
    parser.add_argument("--dist", type=Path, default=Path("dist-release"))
    parser.add_argument("--version", required=True)
    args = parser.parse_args()
    if args.operation == "ensure-draft":
        ensure_draft(args.version, os.environ["SOURCE_SHA"])
    elif args.operation == "stage-github":
        stage_github(args.dist, args.version)
    else:
        commit(args.dist, args.version, os.environ["SOURCE_SHA"])


if __name__ == "__main__":
    main()
