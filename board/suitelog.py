#!/usr/bin/python3
"""suitelog.py <tag> [--log PATH]: the tests job's suite log of a release, for the dev board's Suite log pane (the
maintainer: "is there a way to see the suite log in devboard? as a popup if it is supported maybe?"). One JSON object:
{"tag", "path", "failed": [{"name", "lines"}], "log": [lines], "cut", "missing"}.

What failed first: each failed test (its class and name, the last frame of its traceback and the error's first
lines) and each check of tests/run.sh that failed (its words and where), from the rerun when it ran tests and failed
too, else from the full run (the rerun alone holds what still fails; a rerun that ran nothing leaves the full run's).
Then the whole log: the full run's, then the rerun's, its last LINES lines (the cut ones counted). The log is
sessions/suite-<sha7>.log of the release's commit (run-queue.sh suite); --log reads another file. Read only."""
import importlib.util
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "runner"))
import paths  # noqa: E402

REPO = os.path.expanduser("~/Workspace/pr-watch")
TEST = os.path.expanduser("~/Workspace/pr-watch-test/")  # where the tests job runs: its paths shown from there
LINES = 4000                                            # the whole log, from its end: a full run is about 2,600
HEAD = re.compile(r"^(FAIL|ERROR): (\S+) \(([\w.]+)\)")
SEP = re.compile(r"^(-{20,}|={20,})$")
NOT_THE_ERROR = ("Traceback", "During handling", "The above exception")
SHOWN = 6                                               # lines a failure shows


def checks_of():
    spec = importlib.util.spec_from_file_location("failed_tests", os.path.join(paths.ROOT, "runner", "failed-tests.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.checks


def failures(lines):
    """[{"name", "lines"}]: each failed test once, in the log's order, with the last frame of its traceback and the
    error's first lines."""
    out, seen, i = [], set(), 0
    while i < len(lines):
        m = HEAD.match(lines[i])
        if not m:
            i += 1
            continue
        name = f"{m.group(3).replace('tests.', '', 1)}.{m.group(2)}"
        j = i + 1
        while j < len(lines) and not lines[j].startswith("Traceback") and not HEAD.match(lines[j]):
            j += 1                                      # its docstring and the line of dashes
        block, k = [], j + 1
        while k < len(lines) and not SEP.match(lines[k]) and not HEAD.match(lines[k]):
            block.append(lines[k])
            k += 1
        at = next((n for n, l in enumerate(block) if l.strip() and not l[0].isspace() and not l.startswith(NOT_THE_ERROR)), None)
        shown = block[max(0, at - 2):] if at is not None else block[-3:]
        if name not in seen:
            seen.add(name)
            out.append({"name": name, "lines": [l.rstrip().replace(TEST, "") for l in shown if l.strip()][:SHOWN]})
        i = k
    return out


def failed(lines):
    return failures(lines) + [{"name": name, "lines": [words, *where]} for _, name, words, where in checks_of()(lines)]


def read(path):
    try:
        with open(path, errors="replace") as f:
            return f.read().splitlines()
    except OSError:
        return None


def suite_log(tag, path=None):
    if not path:
        sha = subprocess.run(["git", "-C", REPO, "rev-list", "-n1", tag], capture_output=True, text=True).stdout.strip()
        path = os.path.join(paths.ROOT, "sessions", f"suite-{sha[:7]}.log") if sha else ""
    full = read(path) if path else None
    if full is None:
        return {"tag": tag, "path": path, "failed": [], "log": [], "cut": 0,
                "missing": f"No suite log for {tag}" + (f": {os.path.relpath(path, paths.ROOT)} is gone." if path else ".")}
    rerun = read(path + ".rerun")
    ran = rerun and any(re.match(r"Ran [1-9]\d* tests?", l) for l in rerun) and not any(l.startswith("ALL CHECKS PASSED") for l in rerun)
    whole = full + (["", "── the rerun of the failed tests alone " + "─" * 40] + rerun if rerun else [])
    return {"tag": tag, "path": os.path.relpath(path, paths.ROOT) if path.startswith(paths.ROOT) else path,
            "failed": failed(rerun if ran else full), "log": whole[-LINES:], "cut": max(0, len(whole) - LINES), "missing": ""}


if __name__ == "__main__":
    args = [a for a in sys.argv[1:]]
    log = args[args.index("--log") + 1] if "--log" in args[:-1] else None
    tags = [a for a in args if a != "--log" and a != log]
    if len(tags) != 1:
        sys.exit(__doc__.strip().splitlines()[0])
    print(json.dumps(suite_log(tags[0], log)))
