"""progressbase.py: what progress.py's parts share, imported once so they share it: the folders (runner/paths.py), the
arguments, the time of the read, git's and ps's answers (once a read: one answer), time stamps, titles and the processes.

  progressrunner.py   the two runners: their lines, their processes, their build sessions and suites, why one stopped
  progressflight.py   the item in flight: its check, push and release, and its four stages
  progresslists.py    releases, the Queue and the Bugs, sessions and their cost, usage and the pause
"""
import datetime
import functools
import importlib.util
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "runner"))
import paths  # noqa: E402   the tools' folders and their shared files

T, S = paths.ROOT, paths.STATE                        # the tools root; state/: what the runners write as they run
W = os.path.expanduser("~/Workspace")
REPO, TEST, REL = f"{W}/pr-watch", f"{W}/pr-watch-test", f"{W}/pr-watch-release"
run = functools.lru_cache(maxsize=None)(lambda *c: subprocess.run(c, capture_output=True, text=True).stdout.strip())   # once a read: one answer
now = datetime.datetime.now()
JSON = "--json" in sys.argv


def load(path):
    spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3].replace("-", "_"), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BOARD = load(os.path.join(paths.BOARD, "boardstate.py")) if JSON else None   # the dev board's other readers (read only)
TJ = load(os.path.join(paths.BOARD, "testsjob.py"))                           # the tests job: its state file and its log lines
arg = lambda name, default: sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default
TESTS_JOB = arg("--tests-job", paths.TESTS_JOB)
LOG = arg("--log", paths.QUEUE_LOG)                  # --log, --work: another queue.log and WORK.md (a check of states)
WORK = arg("--work", "")
GATE = arg("--gate", paths.GATE)                      # --gate: another gate.json (the board's box writes the live one)


@functools.lru_cache(maxsize=None)                    # the same lines are read many times a read
def stamp(l):
    return datetime.datetime.strptime(l[:16], "%Y-%m-%d %H:%M") if re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d", l) else None


def when(at):                                         # pr-watch's rule: 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41
    days = (now.date() - at.date()).days
    if days == 0:
        return f"{at:%H:%M}"
    if days == 1:
        return f"yesterday {at:%H:%M}"
    if days < 7:
        return f"{at:%a %H:%M}"
    return f"{at.day} {at:%b}".replace("Sep", "Sept") + f" {at:%H:%M}"


def title(subject):                                   # a commit subject is its title, then the whole story
    return subject.split(". ", 1)[0].rstrip(".")


def secs(etime):                                      # ps etime: [[dd-]hh:]mm:ss
    days, _, rest = etime.strip().rpartition("-")
    parts = [int(p) for p in rest.split(":")]
    while len(parts) < 3:
        parts.insert(0, 0)
    return (int(days) if days else 0) * 86400 + parts[0] * 3600 + parts[1] * 60 + parts[2]


def ps():
    """[(pid, ppid, seconds running, command)] of every process."""
    found = []
    for l in run("ps", "-ax", "-o", "pid=,ppid=,etime=,command=").splitlines():
        pid, ppid, etime, command = l.split(None, 3)
        found.append((pid, ppid, secs(etime), command))
    return found


def procs(pattern, where=None, table=None):
    """[(seconds running, command, pid)] of the processes matching <pattern>; with <where>, only those working in that
    folder (the tests job's suite runs in ../pr-watch-test; a build session's own test runs in ../pr-watch-dev are not it)."""
    return [(s, command, pid) for pid, _, s, command in (table or ps())
            if re.search(pattern, command) and (where is None or cwd(pid) == os.path.realpath(where))]


def cwd(pid):
    out = run("lsof", "-a", "-p", pid, "-d", "cwd", "-Fn")
    return next((os.path.realpath(l[1:]) for l in out.splitlines() if l.startswith("n")), None)
