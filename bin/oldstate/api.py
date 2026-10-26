"""The old-state feature: PR Watch's state folder lives in ~/.pr-watch, and a folder from before the move (the
tickets folder's .pr-watch, Application Support's state) is named in the Errors panel until it is gone: with the
programs that still use it ("Quit and reopen these"), or, when none does, with the line that removes it. Looked at
most every 15 minutes (the lists of lsof and ps cost a second). README.md beside it: what it takes, what it gives.

It hooks one point, check. Each name it gives is typed; tests/typecheck.py checks the types."""
from __future__ import annotations

import os
import sys
from typing import TYPE_CHECKING

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log, movehome  # noqa: E402
from oldstate import users  # noqa: E402

if TYPE_CHECKING:
    from typing import Any, Dict, List, Tuple

    from core.host import Host

FILE = "oldstate.json"                                 # {"at": the last look, "folders": the folders named then}
SOURCE = "state folder"                                # the Errors panel's name for this feature's records
FAILED = "The old state folders were not checked"
EVERY = 15 * 60                                        # s between two looks


def _group(folder: str) -> str:
    return f"old-state-{folder}"


def _programs(found: List[Tuple[int, str]]) -> str:
    """"Docker Desktop (47110, 47295), zsh (812)": the pids of each name together."""
    names: Dict[str, List[str]] = {}
    for pid, name in found:
        names.setdefault(name, []).append(str(pid))
    return ", ".join(f"{name} ({', '.join(pids)})" for name, pids in names.items())


def _name(host: Host, folder: str, state_dir: str) -> None:
    found = users.of(folder)
    if found:
        host.report(SOURCE, "warning", f"{folder} is PR Watch's old folder, still used by {_programs(found)}. "
                    "Quit and reopen these.", group=_group(folder), state_dir=state_dir, recovers=True)
    else:
        host.report(SOURCE, "info", f"{folder} is PR Watch's old folder and nothing uses it.",
                    fix_hint=f"rm -rf '{folder}'", group=_group(folder), state_dir=state_dir, recovers=True)


def _after_check(host: Host, config: Dict[str, Any], state_dir: str, at: str) -> None:
    """The check's turn. Never raises: a failure is one record in the Errors panel, and the next check tries again."""
    try:
        path = os.path.join(state_dir, FILE)
        kept = files.read_json(path)
        passed = clock.since(kept.get("at"), clock.parse_stamp(at))
        if passed is not None and 0 <= passed < EVERY:
            return
        folders = movehome.old_states(config.get("tickets_dir"), state_dir)
        for folder in folders:
            _name(host, folder, state_dir)
        for gone in set(kept.get("folders") or []) - set(folders):
            host.recovered(SOURCE, "", group=_group(gone), state_dir=state_dir)
        files.write_json(path, {"at": at, "folders": folders})
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: tried again at the next check
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)


def register(host: Host) -> None:
    """Names the old state folders at each check of the watcher (check)."""
    host.on("check", lambda config, state_dir, at: _after_check(host, config, state_dir, at))
