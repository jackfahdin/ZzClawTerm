"""Narrow subprocess adapters; never echo credentials or remote error bodies."""

from __future__ import annotations

import json
import os
from pathlib import Path
import re
import subprocess


def command(args: list[str]) -> str:
    result = subprocess.run(args, capture_output=True, text=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{args[0]} {args[1]} failed (exit {result.returncode})")
    return result.stdout


def gh(*args: str) -> str:
    return command(["gh", *args, "--repo", os.environ["GITHUB_REPOSITORY"]])


def api(path: str, *args: str) -> str:
    return command(["gh", "api", f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}", *args])


def tag_sha(tag: str) -> str:
    value = json.loads(api(f"git/ref/tags/{tag}"))["object"]
    for _ in range(8):
        if value["type"] == "commit":
            if not re.fullmatch(r"[0-9a-f]{40}", value["sha"]):
                raise ValueError("invalid tag SHA")
            return value["sha"]
        if value["type"] != "tag":
            break
        value = json.loads(api(f"git/tags/{value['sha']}"))["object"]
    raise ValueError("tag does not resolve to a commit")


def release(tag: str) -> dict:
    return json.loads(gh("release", "view", tag, "--json", "tagName,isDraft,isPrerelease,body,name,targetCommitish,assets"))


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    temporary.replace(path)
