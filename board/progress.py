#!/usr/bin/python3
"""progress.py [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--work PATH] [--gate PATH]: /progress
outside the dev board, for the progress skill (it lives in pr-watch's .claude/skills/progress and calls this file).

The read is the board's own now, in TypeScript (devboard/hooks/reader/): this file hands its arguments to
devboard/progress.mjs, which runs that read with node and prints the same lines (or with --json what the board draws).
In a session the board runs in, /progress says it with no Claude turn. Kept until the skill calls /progress itself."""
import os
import subprocess
import sys

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLI = os.path.join(TOOLS, "devboard", "progress.mjs")


def node():
    """The runner's own way to node (runner/ts.sh find_node): the first that runs .ts files, on PATH, else Homebrew's,
    else nvm's newest."""
    r = subprocess.run(["/bin/bash", "-c", '. "$0"; find_node', os.path.join(TOOLS, "runner", "ts.sh")],
                       capture_output=True, text=True)
    return r.stdout.strip() or None


if __name__ == "__main__":
    found = node()
    if not found:
        sys.exit("progress.py: no node that runs TypeScript (22.18 or newer); the read runs in node now (devboard/progress.mjs)")
    os.execv(found, [found, "--no-warnings", CLI, *sys.argv[1:]])
