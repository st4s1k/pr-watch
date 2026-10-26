"""The processes of a build, whatever tool runs it: a table, one row per tool, like bin/guard/buildcommands.py. The review
lock's heartbeat (bin/review-status.py) and the wait for a build (bin/buildwait.py) read it. A tool is one more row.
A row matches a process's whole command line from its start, so a shell or a search whose text only names a build
(`pgrep -f plexus.classworlds`, `grep gradle`) is no build."""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import commands  # noqa: E402

PATH = r"(?:\S*/)?"                                    # a program, with or without its folder
NODE = rf"(?:{PATH}node\s+)?{PATH}"                   # a JavaScript tool runs under node, or as its own name
BUILDS = (
    ("Maven", rf"{PATH}java\b.*(?:plexus\.classworlds|surefirebooter)"),
    ("Gradle", rf"{PATH}java\b.*(?:GradleDaemon|GradleWrapperMain|gradle-launcher|GradleWorkerMain)"),
    ("npm, yarn, pnpm", rf"{NODE}(?:npm|yarn|pnpm)(?:-cli\.js)?\s+(?:test|run|ci|install|build)\b"),
    ("Go", rf"{PATH}go\s+(?:test|build|vet)\b"),
    ("Cargo", rf"{PATH}cargo\s+(?:test|build|check)\b"),
    ("pytest", rf"(?:{PATH}pytest\b|{PATH}python[\d.]*\s+-m\s+pytest\b)"),
    ("tox", rf"{PATH}tox\b"),
    ("unittest", rf"{PATH}python[\d.]*\s+-m\s+unittest\b(?!_)"),
    ("PR Watch's own tests", rf"(?:(?:{PATH}bash\s+)?{PATH}tests/run\.sh\b|{PATH}python[\d.]*\s+{PATH}tests/parallel\.py\b)"),
)
LISTING = ["ps", "-axo", "pid=,ppid=,command="]
_ROWS = [(tool, re.compile(rf"^{pattern}")) for tool, pattern in BUILDS]


def is_build(command):
    """True when `command` (a process's command line) is a build of a tool of BUILDS."""
    return any(row.match(command) for _, row in _ROWS)


def listing():
    """The machine's processes as `ps` prints them: `pid ppid command` per line."""
    return commands.outside(LISTING, timeout=20).stdout


def running(text, me=None, held=()):
    """[(pid, command)] of each build in the ps `text`, not the process `me` (default: this one) and not its callers,
    up the chain of parents: the shell that runs a wait names the build it waits for. Not a pid of `held` either: a
    test run that holds for a waiting ticket session has not started its build."""
    rows = {}
    for line in text.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit():
            rows[int(parts[0])] = (int(parts[1]), parts[2])
    own = set()
    pid = os.getpid() if me is None else me
    while pid in rows and pid not in own:
        own.add(pid)
        pid = rows[pid][0]
    return [(pid, command) for pid, (_, command) in rows.items() if pid not in own and pid not in held and is_build(command)]
