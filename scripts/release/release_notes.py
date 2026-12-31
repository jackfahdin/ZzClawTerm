"""Generate bounded release notes from the frozen checkout and its history."""

import argparse
import os
from pathlib import Path
import re

from release_io import command


def changes(previous: str | None, current: str) -> str:
    repo = os.environ["GITHUB_REPOSITORY"]
    if previous and previous != current:
        history = [f"{previous}..{current}"]
        link = f"[完整差异](https://github.com/{repo}/compare/{previous}...{current})"
    else:
        history = ["-n", "10", current]
        link = f"[提交历史](https://github.com/{repo}/commits/{current})"
    # A large rebase must still fit GitHub's release body and the updater manifest.
    log = command(["git", "log", "--no-merges", "--max-count=50", "--format=* %s (%h)", *history])
    lines = "\n".join(line[:240] for line in log.splitlines())
    return f"{lines}\n\n{link}\n"


def formal(tag: str) -> str:
    notes = Path("scripts/release/notes") / f"{tag}.md"
    if notes.is_file():
        return notes.read_text(encoding="utf-8")
    current = command(["git", "rev-parse", "HEAD"]).strip()
    tags = command(["git", "tag", "--merged", "HEAD", "--sort=-version:refname", "-l", "v*"])
    previous = next((t for t in tags.splitlines() if t != tag and re.fullmatch(r"v\d+\.\d+\.\d+", t)), None)
    return f"## {tag}\n\n" + changes(previous, current)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True)
    print(formal(parser.parse_args().tag))
