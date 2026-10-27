"""The sessions feature: every session PR Watch starts is named by its job, ticket, repo and PR from one table
(names.py; README.md beside it). make() and new() give a name, give_back() and reserved() take one back when a start
fails, read() gives its parts back, ours() tells PR Watch's sessions from yours, for_pr() finds the session a PR's
messages go to."""
import sys
from typing import Any, ContextManager, Dict, Iterable, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from sessions import names  # noqa: E402

JOBS, TIMER, CHAT, MINE = names.JOBS, names.TIMER, names.CHAT, names.MINE


def make(job: str, repo: str, pr: Optional[int] = None, ticket: Optional[str] = None, round: int = 1) -> str:
    """`<job>-<ticket>-<repo>-<pr>`, then `-<round>` from the second; no PR or no ticket: no such part."""
    return names.make(job, repo, pr, ticket, round)


def new(state_dir: str, job: str, repo: str, pr: Optional[int] = None, ticket: Optional[str] = None) -> str:
    """The next free name of that job on that ticket, repo and PR (`-2` for a second session, `-3`…), kept so a
    session that ended never gives its name to a later one."""
    return names.new(state_dir, job, repo, pr, ticket)


def give_back(state_dir: str, name: str) -> None:
    """Take a name out of those handed out, for a session that never started: the next one is not `-2`."""
    names.give_back(state_dir, name)


def reserved(state_dir: str, job: str, repo: str, pr: Optional[int] = None,
             ticket: Optional[str] = None) -> ContextManager[str]:
    """`with reserved(...) as name:` new()'s name for a start, given back when the block raises (no session ran)."""
    return names.reserved(state_dir, job, repo, pr, ticket)


def read(name: Optional[str], repos: Iterable[str] = ()) -> Optional[Dict[str, Any]]:
    """{job, ticket, repo, pr, round, old} of a session's name, from the names of before too; None for any other.
    repo and pr need `repos`, the names of the repos."""
    return names.read(name, repos)


def ours(name: Optional[str]) -> bool:
    """True for a session PR Watch started for its own work (a job, a chat, the timer), not one it opened for you."""
    return names.ours(name)


def for_pr(rows: Iterable[Dict[str, Any]], repos: Iterable[str], repo: str, pr: int,
           jobs: Tuple[str, ...] = ("fix", "check", "conflict")) -> Optional[Dict[str, Any]]:
    """The session row (`tmux`, `updated`) updated last whose name the table gives to that job, repo and PR."""
    return names.for_pr(rows, repos, repo, pr, jobs)
