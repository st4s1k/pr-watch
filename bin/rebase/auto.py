"""Auto-rebase: a PR of yours that fell behind main is rebased on main and pushed, by the watcher's check (one at a
time, after its GitHub reads: bin/minesteps.py), while Auto-rebase is on (auto_rebase.on, off by default: the switch
next to "My PRs", one for every repo; a repos[].auto_rebase.on an earlier version wrote is ignored). Every check while
it is on rebases each PR of yours that is behind main, also one that was behind already. Rebase now (now.py) runs the
same steps once, whatever the switches say (not basemerged.py's); one run at a time (turn()).

Only a PR of yours whose base is the default branch, from a branch of the same repo (a fork's is left alone), never
while a private review of it runs; the PRs of yours built on one it pushed follow it (stack.py), and one left on the
branch of a PR that merged gets the default branch as its base first (basemerged.py). Each one in pr-watch's own clone
(clone.py), by the steps of steps.py. One try per (main head, PR head) pair: a skip is tried again only when either
moves (outcome.py). While another job holds the PR's branch (bin/branchhold/) it waits and is tried at the next check.
Each push and each skip is one line in actions.log, a skip also one warning in errors.log. The
result per PR is in <state_dir>/rebase/<repo>.json (results.py): the My PRs card shows it.
"""
from __future__ import annotations

import contextlib
import fcntl
import os
import sys
from typing import Any, Callable, Collection, Dict, Iterator, List, Optional, Set, TextIO

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from branchhold import api as branchhold  # noqa: E402
from core.host import Host  # noqa: E402
from rebase import basemerged, clone, held, outcome, results, stack, steps  # noqa: E402


def on(config: Dict[str, Any]) -> bool:
    """Auto-rebase on: the switch at the right of My PRs' title, for every repo."""
    return bool((config.get("auto_rebase") or {}).get("on"))


@contextlib.contextmanager
def turn(config: Dict[str, Any], wait: bool) -> Iterator[Optional[TextIO]]:
    """One rebase run at a time on this Mac (the watcher's, a Rebase now; a clone's tidy-up takes it too, so none
    starts meanwhile): held, or None when another runs and `wait` is False."""
    folder = os.path.join(config["state_dir"], results.FOLDER)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, ".turn"), "w") as held:
        try:
            fcntl.flock(held, fcntl.LOCK_EX | (0 if wait else fcntl.LOCK_NB))
        except BlockingIOError:
            yield None
            return
        yield held


def busy(sessions: Dict[str, Any], repo_name: str) -> Set[int]:
    """The PR numbers of that repo a review pass runs on now (bin/background.py's listing()["sessions"])."""
    return {int(key.split("#")[1]) for key, record in sessions.items() if key.split("#")[0] == repo_name
            and isinstance(record, dict) and record.get("phase") == "reviewing"}


def run_repo(host: Host, config: Dict[str, Any], repo: Dict[str, Any], mine: List[Dict[str, Any]],
             review: steps.Review, busy: Collection[int] = (), stop: Callable[[], bool] = lambda: False,
             forget: bool = True) -> List[str]:
    """The rebases of one repo: mine: [{number, head, base, branch, cross}] (the watcher's "# mine" lines: all your
    open PRs there); review: what becomes of a PR's private review after its push (bin/myprs/selfcarry.py's
    review_after_rebase()); busy: the PR numbers a private review runs on now (tried at a later check); stop(): True
    once the watcher is shut down meanwhile (no further PR starts); forget: drop the results of PRs not in `mine` (not
    when the PR list came back full). Returns the actions.log lines it wrote."""
    if forget:
        results.forget_closed(host, config, repo["name"], {int(pr["number"]) for pr in mine})
    mine = list(filter(stack.pushable, mine))
    if not mine:
        return []
    base = clone.default_branch(host, repo)
    candidates = [pr for pr in mine if pr.get("base") == base]
    stranded = basemerged.stranded(host, repo, mine, base, busy)
    if not candidates and not stranded and not stack.waiting(host, config, repo, mine):
        return []
    with turn(config, wait=False) as held:         # None: a Rebase now runs
        return run_turn(host, config, repo, mine, candidates, stranded, base, busy, stop, review) if held else []


def run_turn(host, config, repo, mine, candidates, stranded, base, busy, stop, review):
    where, main = clone.prepare(host, config, repo, base)
    said = basemerged.run(host, config, repo, where, stranded, base, main, busy, stop, review)
    for pr in candidates:
        number, head = int(pr["number"]), pr["head"]
        if stop():
            break
        last = results.results(host, config, repo["name"]).get(number) or {}
        replaced = last.get("state") == "rebased" and last.get("head") == head   # a Rebase now just pushed it
        if replaced or not outcome.ready(host, config, repo, where, number, main, head, busy):
            continue
        if outcome.on_main(host, config, repo, where, number, main, head):
            continue
        if held.holds(config, repo, where, number, main, head):
            held.record(host, config, repo, number, main, head)
            continue
        if branchhold.take(config["state_dir"], repo["name"], number, "rebase", host.clock()):
            continue                                  # another job holds the branch: tried again at the next check
        try:
            said.append(outcome.record(host, config, repo, number, head, steps.rebase_one(
                host, config, repo, where, dict(pr, number=number), base, main, review)))
        finally:
            branchhold.give(config["state_dir"], repo["name"], number, "rebase")
    return said + [line for _, _, line in stack.follow(host, config, repo, where, mine, review, busy, stop) if line]
