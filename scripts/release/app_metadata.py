"""Application metadata shared by the native and Ubuntu 20.04 packagers."""

from functools import lru_cache
import json
from pathlib import Path
import subprocess
from typing import NamedTuple


class AppMetadata(NamedTuple):
    version: str
    homepage: str


@lru_cache(maxsize=1)
def app_metadata() -> AppMetadata:
    root = Path(__file__).resolve().parents[2]
    try:
        import tomllib
    except ModuleNotFoundError:
        # Ubuntu 20.04 ships Python 3.8. Cargo resolves workspace inheritance.
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--locked", "--offline", "--format-version=1"],
            cwd=root,
        ))
        package = next(p for p in metadata["packages"] if p["name"] == "zzclawterm-app")
    else:
        with (root / "Cargo.toml").open("rb") as handle:
            package = tomllib.load(handle)["workspace"]["package"]

    return AppMetadata(package["version"], package["homepage"])
