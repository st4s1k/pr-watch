"""The reference repos (config "reference_repos": local git folders, e.g. an architecture repo or a shared library),
read at their latest main: fetched first, then read from origin/<default branch>, never from the folder's own files.
Nothing here pulls, checks out, resets or writes a file there: a fetch moves only origin/<default branch>, never the
work tree, the index, HEAD, a local branch, another remote branch, origin/HEAD, a tag or FETCH_HEAD. The person may
have their own work in those folders.

Usage:
    refs.py sync [--json]            git fetch every repo's default branch at once (each call to origin 60 s at
                                     most) and record, in <state_dir>/refs.json, when, and the commit
                                     origin/<default branch> is at: "the commit read". A failed fetch is recorded with its message; the last good one
                                     stays the commit read. Exit 1 when one failed
    refs.py status [--json]          per repo: the last fetch, the commit read, the last failure (no network)
    refs.py ls <repo> [<dir>]        a folder's names at the commit read ("/" after a folder)
    refs.py show <repo> <path>       one file at the commit read
    refs.py grep [<option>...] <pattern> [<repo>] [-- <path>...]
                                     git grep at the commit read, in one repo or all: "<repo>:<path>:<line>:<text>".
                                     Options (-i, -w, -l, -E, -C 2, -e <pattern> ...) go before the pattern.
                                     Exit 1: no match
    refs.py diff <repo> <from> [-- <path>...]
                                     what changed in those paths (all, with none) between the commit <from> and the
                                     commit read: for a pass that checks only a change
    refs.py permalink <repo> <path> [<line>|<from>-<to>]
                                     the web link to that file (or folder) at the commit read, on github.com or an
                                     Enterprise host (from origin's URL), for a comment or an answer

<repo> is the folder's name as status prints it (its last part, or more of its path when two folders share it:
team1/platform) or its path. The default branch is origin's HEAD, else main, else master.
A read notes on stderr when the repo was never fetched here, its last sync failed, or is over an hour old.
A review's session (PR_WATCH_BACKGROUND) also keeps which files show and grep read, at which commit, in
<state_dir>/refs-reads/<session>.json: ls, diff and permalink keep none.

Environment: PR_WATCH_LOCAL_REMOTES_ONLY=1 fetches only from a remote that is a local folder (the test sandbox);
PR_WATCH_NOW fixes the clock and PR_WATCH_FETCH_TIMEOUT the 60 s (tests).
"""
from __future__ import annotations

import json
import sys
from datetime import datetime
from typing import TYPE_CHECKING, Any, Callable, Dict, List

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from refs import reads  # noqa: E402
from refs.refs import Record, ago, as_of, status, sync  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host


def line(record: Record, now: datetime) -> str:
    """"fetched 5 min ago · main at abc1234", as the dashboard's Settings says it."""
    at = f"{record['branch']} at {record['sha'][:7]}" if record["sha"] else ""
    if record["error"]:
        return record["error"] + (f" · reading {at} {as_of(record)}" if at else "")
    if not record["fetchedAt"]:
        return "not fetched yet"
    return f"fetched {ago(record['fetchedAt'], now)} · {at}"


def told(action: str, records: List[Record], now: datetime) -> None:
    """sync: "<repo>: main at abc1234", or why its fetch failed; status: the Settings line and the folder."""
    if not records:
        print("no reference repos (Settings → Reference repos, or reference_repos in config.json)")
    for record in records:
        if action == "sync" and not record["error"]:
            print(f"{record['name']}: {record['branch']} at {record['sha'][:7]}")
        else:
            print(f"{record['name']}: {line(record, now)}" + (f"  ({record['path']})" if action == "status" else ""))


def run(host: Host, load: Callable[[], Dict[str, Any]], args: List[str]) -> None:
    """The command line above, on `host` (its clock, its report); load() reads the config once the command is
    known. Exits as each command says."""
    if not args or args[0] in ("-h", "--help"):
        sys.exit(__doc__)
    action, rest = args[0], args[1:]
    config = load()
    try:
        if action in ("sync", "status"):
            records = sync(host, config) if action == "sync" else status(config)
            if "--json" in rest:
                print(json.dumps({"repos": records}, indent=1))
            else:
                told(action, records, host.clock())
            sys.exit(1 if action == "sync" and any(record["error"] for record in records) else 0)
        elif action == "show" and len(rest) == 2:
            reads.show(host, config, *rest)
        elif action == "ls" and len(rest) in (1, 2):
            reads.ls(host, config, *rest)
        elif action == "grep":
            sys.exit(0 if reads.grep(host, config, rest) else 1)
        elif action == "diff" and len(rest) >= 2 and (len(rest) == 2 or rest[2] == "--"):
            reads.diff(host, config, rest[0], rest[1], rest[3:])
        elif action == "permalink" and len(rest) in (2, 3):
            print(reads.permalink(host, config, *rest))
        else:
            sys.exit(__doc__)
    except RuntimeError as failure:
        sys.exit(f"refs.py: {failure}")
