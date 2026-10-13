"""GitHub reads through gh: the REST reads asked conditionally (Read).

A plain REST read (`gh api <path>`, with --jq or not) goes with -i, to see the ETag of GitHub's answer, and with
If-None-Match: the ETag of the last answer to the same call. GitHub answers an unchanged one with a 304, tiny and,
with a gh login, not counted against the API limit: the kept answer is used. A changed one (a 200) is kept for the
next. GraphQL has no ETag: it goes as it is, as do writes and a call with flags of its own (-i, -H, --paginate).
core/github.py's gh_run asks through here (prwatch plugs it in: github.KEPT, with the state folder), so the
watcher's check, the dashboard and the passes all do.

Kept per call (the host and its arguments) in <state_dir>/gh-etags/, one file each, written whole and renamed into
place: those processes read the same calls side by side. A file not read for a week goes (prune(), at a process's
first read). A kept answer that cannot be read or written makes only a full read: nothing to report.
"""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
from typing import Any, Dict, List, Optional, Sequence, Set

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import clock  # noqa: E402
from core.files import write_text  # noqa: E402
from core.github import head  # noqa: E402

FOLDER = "gh-etags"                                    # <state_dir>/gh-etags/<hash of the call>.json
KEEP_FOR = 7 * 24 * 3600                               # a kept answer not read for a week goes
PRUNED: Set[str] = set()                               # the folders pruned in this process


def plain_read(args: Sequence[Any]) -> bool:
    """True for `api <path>` and `api <path> --jq <filter>`: a REST GET with no flags of its own."""
    args = [str(arg) for arg in args]
    if args[:1] != ["api"] or len(args) < 2 or args[1] == "graphql" or args[1].startswith("-"):
        return False
    return len(args) == 2 or (len(args) == 4 and args[2] in ("--jq", "-q"))


def folder(state_dir: str) -> str:
    """Where the kept answers are: <state_dir>/gh-etags."""
    return os.path.join(state_dir, FOLDER)


def kept(path: str, call: List[str]) -> Optional[Dict[str, Any]]:
    """The answer kept for `call` ({"call", "etag", "out"}), or None."""
    try:
        with open(path) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return None
    whole = isinstance(found, dict) and found.get("etag") and isinstance(found.get("out"), str)
    return found if whole and found.get("call") == call else None


def touch(path: str) -> None:
    """Marks a kept answer read now (the clock's now: prune() measures with it)."""
    moment = clock().timestamp()
    try:
        os.utime(path, (moment, moment))
    except OSError:
        pass


def keep(path: str, call: List[str], etag: str, out: str) -> None:
    """Keeps a 200's answer for the next read of `call`, written whole (core/files.py's write_text)."""
    try:
        write_text(path, json.dumps({"call": call, "etag": etag, "out": out}))
    except OSError:
        return
    touch(path)


def prune(where: str) -> None:
    """Once per process and folder: drops the kept answers (and a killed write's leftover) not read for KEEP_FOR."""
    if where in PRUNED:
        return
    PRUNED.add(where)
    oldest = clock().timestamp() - KEEP_FOR
    try:
        names = os.listdir(where)
    except OSError:
        return
    for name in names:
        try:
            if os.path.getmtime(os.path.join(where, name)) < oldest:
                os.remove(os.path.join(where, name))
        except OSError:
            pass


class Read:
    """One plain REST read, asked with the ETag of its last answer, kept in the state folder `state_dir`: `args` to
    run gh with, answer() what it gave."""

    def __init__(self, host: str, args: Sequence[Any], state_dir: str) -> None:
        self.call = [host, *map(str, args)]
        name = hashlib.sha256(json.dumps(self.call).encode()).hexdigest()[:32]
        self.path = os.path.join(folder(state_dir), name + ".json")
        prune(os.path.dirname(self.path))
        self.kept = kept(self.path, self.call)
        self.args = [*args, "-i", *(["-H", f"If-None-Match: {self.kept['etag']}"] if self.kept else [])]

    def answer(self, result: subprocess.CompletedProcess) -> subprocess.CompletedProcess:
        """gh's finished process as the call without -i gives it, the head taken off: a 304 is the kept answer
        (exit 0; gh exits 1 on it), a 200 with an ETag is kept for the next. No head (the network failed before
        GitHub answered): as it is."""
        answered = head(result.stdout)
        if not answered:
            return result
        status, etag, body = answered
        if status == 304 and self.kept:
            touch(self.path)
            return subprocess.CompletedProcess(result.args, 0, self.kept["out"], "")
        if status == 200 and result.returncode == 0 and etag:
            keep(self.path, self.call, etag, body)
        return subprocess.CompletedProcess(result.args, result.returncode, body, result.stderr)


def conditional(host: str, args: Sequence[Any], state_dir: str) -> Optional[Read]:
    """A Read for a plain REST read, kept in the state folder `state_dir`, else None: the call goes as it is."""
    return Read(host, args, state_dir) if plain_read(args) else None
