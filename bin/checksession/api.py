"""A required check still red after one rerun gets its own session (README.md beside it: what it takes, what it gives,
the files it owns). It hooks nothing: the threads' turn (bin/threadcarry.py) calls due(), the card and the
needs-your-call read the record, and the watcher's step tidies (bin/minesteps.py). What it needs of the top comes in as
a Top (core/sessiontop.py), which the top hands over (bin/devhands.py SESSION_TOP)."""
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from checksession import due as turn, record, start, staged as words  # noqa: E402
from core import moved  # noqa: E402
from core import tmux  # noqa: E402
from core import clock  # noqa: E402
from core.sessiontop import Top  # noqa: E402
from thread.api import check_id, pr_of  # noqa: E402

LEAVES = timedelta(minutes=1)                          # a session that is done is closed this long after its end
WHO = "PR Watch's check session"
CALL = "The check session could not fix {check}: {why}"

# ---------- the modules moved in whole (core/moved.py): `from checksession.api import checktell` ----------
MODULES = ("checktell",)
__getattr__ = moved.reach(__name__, MODULES)

# run(top, config, repo, number): the start claim() spawned; staged(top, config, repo, number, session, note) and
# give_up(config, repo, number, session, why): the session's words (bin/devhands.py runs all three)
run, staged, give_up, USAGE = start.run, words.staged, words.give_up, words.__doc__


def due(top: Top, config: Dict[str, Any], now: datetime, **swapped: Any) -> List[str]:
    """The threads' turn: each red required check rerun once, then given its session (due.py). Returns what to log."""
    return turn.due(top, config, now, **swapped)


def owner(config: Dict[str, Any], repo_name: str, number: int, now: Optional[datetime] = None) -> Optional[Dict[str, Any]]:
    """{"id": "check:<name>", "who", "since"} while a session has the PR's check, else None: the card's owner line."""
    kept = record.on_it(config["state_dir"], repo_name, number, now or clock.now())
    return {"id": check_id(kept["check"]), "who": kept.get("name") or WHO, "since": kept["at"]} \
        if kept and kept.get("check") else None


def call(config: Dict[str, Any], repo_name: str, number: int) -> List[Dict[str, Any]]:
    """[{"key", "id", "text"}]: the call of a check the session gave back or could not push, for the PR."""
    kept = record.of(config["state_dir"], repo_name, number)
    if kept.get("state") != "call":
        return []
    return [{"key": f"check:{kept.get('name') or kept['key']}:{kept.get('at')}", "id": "",
             "text": CALL.format(check=kept.get("check") or "the check", why=kept.get("why") or "unknown")}]


def tidy(config: Dict[str, Any], repo_name: str, open_numbers: List[int], now: datetime) -> None:
    """The watcher's step: a session that staged or gave back is closed a minute after (the record stays: the card and
    the call read it; the worktree is the PR's, devstart.drop() removes it); the records of PRs no longer open go."""
    state_dir = config["state_dir"]
    for key, kept in record.everything(state_dir).items():
        name, number = pr_of(key)
        if name != repo_name:
            continue
        if number not in open_numbers:
            end(kept)
            record.drop(state_dir, [key])
        elif kept.get("state") in ("staged", "call") and not kept.get("ended") \
                and (clock.since(kept.get("at"), now) or 0) > LEAVES.total_seconds():
            end(kept)
            record.change(state_dir, repo_name, number, {"ended": True})


def end(kept: Dict[str, Any]) -> None:
    """The session's window closed."""
    if kept.get("name"):
        tmux.kill(kept["name"])
