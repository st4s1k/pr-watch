#!/usr/bin/python3
"""progress.py [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--work PATH] [--gate PATH]: /progress
outside the dev board, for the progress skill (it lives in pr-watch's .claude/skills/progress and calls this file).

The read is the board's own now, in TypeScript (devboard/hooks/reader/): this file hands its arguments to
devboard/progress.mjs, which runs that read with node and prints the same lines (or with --json what the board draws).
In a session the board runs in, /progress says it with no Claude turn. Kept until the skill calls /progress itself."""
import glob
import os
import re
import shutil
import sys

CLI = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "devboard", "progress.mjs")


def version(path):
    """An nvm node's version as numbers, from its folder: .../node/v24.15.0/bin/node -> (24, 15, 0)."""
    return tuple(int(n) for n in re.findall(r"\d+", path.split("/node/")[-1].split("/")[0]))


def node():
    """node on PATH, else Homebrew's, else nvm's newest (v24 before v9: by number, not by name)."""
    found = shutil.which("node")
    if found:
        return found
    nvm = sorted(glob.glob(os.path.expanduser("~/.nvm/versions/node/*/bin/node")), key=version, reverse=True)
    return next((p for p in ["/opt/homebrew/bin/node", "/usr/local/bin/node"] + nvm if os.path.exists(p)), None)


if __name__ == "__main__":
    found = node()
    if not found:
        sys.exit("progress.py: no node found; the read runs in node now (devboard/progress.mjs)")
    os.execv(found, [found, "--no-warnings", CLI, *sys.argv[1:]])
