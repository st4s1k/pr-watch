"""A conflict with main gets its own session (README.md beside it: what it takes, what it gives, the files it owns). It
hooks nothing: Solve (bin/solveconflict.py) claims a start, the card and the needs-your-call read the record, and the
watcher's step tidies (bin/minesteps.py). What it needs of the top comes in as a Top (core/sessiontop.py), which the
top hands over (bin/devhands.py SESSION_TOP)."""
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from conflictsession import record, solved as words, start  # noqa: E402
from core import tmux  # noqa: E402
from core import clock  # noqa: E402
from core.sessiontop import Top  # noqa: E402,F401
from rebase import api as rebase  # noqa: E402
from thread.api import pr_of  # noqa: E402

ON_IT = record.ON_IT
STARTING = timedelta(minutes=20)                       # a start not done by then is over (its process died)
LEAVES = timedelta(minutes=1)                          # a session that is done is closed this long after its end
WHO = "PR Watch's conflict session"
CALL = "The conflict session could not settle the conflict with main: {why}"

# claim(top, config, repo, pr, key, now); run(top, config, repo, number); of(state_dir, repo, number); the session's
# words: solved(top, config, repo, number, session), give_up(config, repo, number, session, why) (bin/devhands.py)
claim, run, of = start.claim, start.run, record.of
solved, give_up, USAGE = words.solved, words.give_up, words.__doc__


def on_it(config: Dict[str, Any], repo_name: str, number: int, now: datetime) -> Optional[Dict[str, Any]]:
    """The record while a session has the PR's conflict, whatever main did since (it finishes the conflict it was
    started for), else None: a start under way for more than STARTING is over, and so is a session whose window is gone."""
    kept = record.of(config["state_dir"], repo_name, number)
    if kept.get("state") not in ON_IT:
        return None
    if kept["state"] == "starting":
        return None if (clock.since(kept.get("at"), now) or 0) > STARTING.total_seconds() else kept
    return kept if tmux.alive(kept.get("name") or "") else None


def card(kept: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """The conflict row's {who, at} while the session is on it, else None."""
    return {"who": kept.get("name") or WHO, "at": kept["at"]} if kept.get("state") in ON_IT else None


def call(config: Dict[str, Any], repo_name: str, number: int) -> List[Dict[str, Any]]:
    """[{"key", "id", "text"}]: the call of a conflict the session gave back or could not push, for the PR."""
    kept = record.of(config["state_dir"], repo_name, number)
    if kept.get("state") != "call":
        return []
    return [{"key": f"conflict:{kept.get('name') or kept['key']}:{kept.get('at')}", "id": "",
             "text": CALL.format(why=kept.get("why") or "unknown")}]


def tidy(config: Dict[str, Any], repo_name: str, open_numbers: List[int], now: datetime) -> None:
    """The watcher's step: a session that solved or gave back is closed a minute after, its worktree gone (the record
    stays: the card and the call read it); the records of PRs no longer open go."""
    state_dir = config["state_dir"]
    for key, kept in record.everything(state_dir).items():
        name, number = pr_of(key)
        if name != repo_name:
            continue
        if number not in open_numbers:
            end(config, repo_name, number, kept)
            record.drop(state_dir, [key])
        elif kept.get("state") in ("solved", "call") and not kept.get("ended") \
                and (clock.since(kept.get("at"), now) or 0) > LEAVES.total_seconds():
            end(config, repo_name, number, kept)
            record.change(state_dir, repo_name, number, {"ended": True})


def end(config: Dict[str, Any], repo_name: str, number: int, kept: Dict[str, Any]) -> None:
    """The session's window closed and its worktree gone."""
    if kept.get("name"):
        tmux.kill(kept["name"])
    rebase.conflict_drop(config, repo_name, number)
