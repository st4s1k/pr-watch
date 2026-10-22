"""A PR that merges after another of its ticket (the plan's "Merges first: <repo>", bin/tickets/parts.py), one entry
per PR that waits, in <state_dir>/after.json:

    {"<repo>#<PR>": {"after": "<repo>#<PR>" it waits for, or "<repo>" while that repo has no PR yet, "key": the
                     ticket, "at": when it was kept, "since": that repo's PR is one opened after it ("" any),
                     "closed": True once that one closed unmerged}}

My PRs' point 4 says "Waits for web #45 to merge" and Merge holds it (bin/myprs/ready.py, bin/automerge/rules.py). At
each check the first one's PR as GitHub has it settles it (settle()): its number once it opens; the entry goes once it
merged; one whose first closed unmerged stays, owner you, till its Clear (clear()). An entry whose own PR is no longer
open goes (forget()). Each change is one line in actions.log, but a keep and a new number."""
import os
import sys
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FILE = "after.json"                                    # in the state folder
Log = Callable[[str, str], Any]                        # the host's log(state_dir, line): actions.log


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FILE)


def words(pr: str) -> str:
    """"web #45" of "web#45"; "web's PR" of "web" (no PR yet)."""
    repo, mark, number = pr.rpartition("#")
    return f"{repo} #{number}" if mark else f"{pr}'s PR"


def keep(state_dir: str, pr: str, first: str, key: str, at: str, since: str = "") -> bool:
    """PR `pr` waits for `first` to merge ("<repo>#<PR>", or "<repo>" before its PR opens) of ticket `key`, a PR
    opened after `since`; True when kept now, False when it waits already (its entry stays as it is)."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        if pr in data:
            return False
        files.write_json(where, {**data, pr: {"after": first, "key": key, "at": at, "since": since, "closed": False}})
    return True


def of(state_dir: str, pr: str) -> Optional[Dict[str, Any]]:
    """{"pr": the one it waits for, in words ("web #45"), "closed": True once that one closed unmerged}, or None."""
    entry = files.read_tables(path(state_dir)).get(pr)
    return {"pr": words(entry["after"]), "closed": bool(entry.get("closed"))} if entry else None


def _settled(entry: Dict[str, Any], found: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """The entry after its first PR as GitHub has it now ({"number", "state"}); None once it merged."""
    repo, _, number = str(entry.get("after")).partition("#")
    if number and int(number) > found["number"]:
        return entry                                      # an older PR of the key: not the one it waits for
    entry = dict(entry, after=f"{repo}#{found['number']}")   # its number, or a newer PR in place of a closed one
    if found["state"] == "merged":
        return None
    return dict(entry, closed=found["state"] == "closed")


Look = Callable[[str, str, str], Optional[Dict[str, Any]]]   # (repo, ticket, since) -> {"number", "state"} or None


def settle(state_dir: str, log: Log, look: Look) -> None:
    """At a check: each entry's first repo looked at (look(): its ticket's newest PR there, opened after the entry's
    "since", as GitHub has it; None: none, or no answer): the entry takes its number; it goes once that PR merged, one
    line each, and is kept "closed" while that PR is closed unmerged. GitHub is asked outside the file's lock."""
    where, merged = path(state_dir), []
    asked = {pr: look(str(entry.get("after")).partition("#")[0], str(entry.get("key")), str(entry.get("since") or ""))
             for pr, entry in files.read_tables(where).items()}
    with files.locked(where):
        data = files.read_tables(where)
        kept = {}
        for pr, entry in data.items():
            found = asked.get(pr)
            now = _settled(entry, found) if found else entry
            if found and now is None:
                merged.append((pr, f"{str(entry['after']).partition('#')[0]}#{found['number']}"))
            elif now is not None:
                kept[pr] = now
        if kept != data:
            files.write_json(where, kept)
    for pr, first in merged:
        log(state_dir, f"{pr} no longer waits: {words(first)} merged")


def forget(state_dir: str, open_prs: List[str]) -> List[str]:
    """The entries of PRs not in `open_prs` ("<repo>#<PR>" of each open PR of yours) go; those dropped."""
    return files.drop_keys(path(state_dir), [pr for pr in files.read_tables(path(state_dir)) if pr not in open_prs])


def clear(state_dir: str, log: Log, pr: str) -> Optional[Dict[str, Any]]:
    """PR `pr` waits for no other PR now (its Clear), one line; the entry it had, or None (no line)."""
    entry = files.read_tables(path(state_dir)).get(pr)
    if entry and files.drop_keys(path(state_dir), [pr]):
        log(state_dir, f"{pr} waits for {words(entry['after'])} no more: you cleared it")
        return entry
    return None
