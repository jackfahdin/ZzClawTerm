"""Narrow subprocess adapters; never echo credentials or remote error bodies."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess


def command(args: list[str]) -> str:
    result = subprocess.run(args, capture_output=True, text=True, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{args[0]} {args[1]} failed (exit {result.returncode})")
    return result.stdout


def gh(*args: str) -> str:
    return command(["gh", *args, "--repo", os.environ["GITHUB_REPOSITORY"]])


def release(tag: str) -> dict:
    return json.loads(gh("release", "view", tag, "--json", "tagName,isDraft,isPrerelease,body,name,targetCommitish,assets"))


def write_json(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    temporary.replace(path)
