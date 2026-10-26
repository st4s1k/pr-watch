"""What still uses an old state folder: a program that has a file of it open (`lsof +D`) and a program that was
started with the folder in its environment (`ps -E`, a DOCKER_CONFIG or a state path), as (pid, name)."""
from __future__ import annotations

import os
import re
import sys
from typing import List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402

LISTERS = ("lsof", "ps")                               # the programs asked: never counted as a user
DOCKER_APP = "Docker Desktop"                          # com.docker.backend, com.docker.build, …
WAIT = 20                                              # s, for lsof on a big folder


def _name(command: str) -> str:
    base = os.path.basename(command)
    return DOCKER_APP if base.startswith("com.docker.") else base


def _open_files(folder: str) -> List[Tuple[int, str]]:
    found, pid = [], 0
    for line in commands.outside(["lsof", "-Fpc", "+D", folder], timeout=WAIT).stdout.splitlines():
        if line.startswith("p") and line[1:].isdigit():
            pid = int(line[1:])
        elif line.startswith("c") and pid:
            found.append((pid, _name(line[1:])))
            pid = 0
    return found


def _environments(folder: str) -> List[Tuple[int, str]]:
    holds = re.compile("=" + re.escape(folder) + r"(/|\s|$)")
    found = []
    for line in commands.outside(["ps", "-Ewwx", "-o", "pid=,command="], timeout=WAIT).stdout.splitlines():
        words = line.split()
        if len(words) > 1 and words[0].isdigit() and holds.search(line) and os.path.basename(words[1]) not in LISTERS:
            found.append((int(words[0]), _name(words[1])))
    return found


def of(folder: str) -> List[Tuple[int, str]]:
    """The programs using `folder`, as (pid, name), each once, the lowest pid first."""
    return sorted(set(_open_files(folder) + _environments(folder)))
