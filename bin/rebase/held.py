"""A move the PR's fix session holds unpushed: its worktree (<state_dir>/checkouts/.dev/<repo>-<PR>, made by
bin/devhands.py) sits on a commit GitHub's head lacks, and that commit is built on main's head already (or has the
patches of GitHub's commits, range-diff all '='). Auto-rebase leaves such a PR alone until the session's push: a
rebase of GitHub's old head would only meet the conflicts the session settled, say "yours to do" and hand the same
move again (team-repo #109, 2026-10-19). The card says "waits for its push"; nothing is handed, logged or told.
Its push moves the head: the PR is looked at again as usual."""
from __future__ import annotations

import os
import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.host import Host  # noqa: E402
from rebase import rangediff, results  # noqa: E402

WHY = "waits"
TEXT = "waits for its push"


def worktree(config: Dict[str, Any], repo_name: str, number: int) -> str:
    return os.path.join(config["state_dir"], "checkouts", ".dev", f"{repo_name}-{int(number)}")


def ahead(config: Dict[str, Any], repo_name: str, where: str, number: int, head: str) -> str:
    """The commit the PR's fix session's worktree sits on when GitHub's head lacks it (the clone has it, it is not on
    GitHub yet), else "". where: pr-watch's clone, which shares its objects with the worktree."""
    place = worktree(config, repo_name, number)
    if not os.path.exists(os.path.join(place, ".git")):
        return ""
    code, mine, _ = git.run(place, "rev-parse", "HEAD")
    if code or not mine or mine == head or git.run(where, "cat-file", "-e", f"{mine}^{{commit}}")[0]:
        return ""
    return "" if not git.run(where, "merge-base", "--is-ancestor", mine, head)[0] else mine   # else on GitHub already


def session_head(config: Dict[str, Any], repo_name: str, where: str, number: int, head: str) -> str:
    """The head a new rebase hand is built from: the worktree's when an earlier hand left it ahead of GitHub's, else
    `head`. A second hand names the commit under the PR's own, which the first hand's rebase already rewrote on the
    branch (team-repo #111, 2026-10-20)."""
    return ahead(config, repo_name, where, number, head) or head


def holds(config: Dict[str, Any], repo: Dict[str, Any], where: str, number: int, main: str, head: str) -> bool:
    """True when the PR's fix session's worktree holds the move unpushed. where: pr-watch's clone, which shares its
    objects with the worktree."""
    mine = ahead(config, repo["name"], where, number, head)
    if not mine:
        return False
    if not git.run(where, "merge-base", "--is-ancestor", main, mine)[0]:
        return True                                   # built on main's head: the move is made
    old_base, new_base = (git.run(where, "merge-base", sha, main) for sha in (head, mine))
    if old_base[0] or new_base[0]:
        return False
    same, _ = rangediff.compare(git.run, where, old_base[1].strip(), head, new_base[1].strip(), mine)
    return bool(same)


def record(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, main: str, head: str) -> None:
    """Keeps "waits for its push" for the card, at this (main head, PR head) pair; no log line, no report, no hook."""
    results.save(host, config, repo["name"], number, {"state": "skipped", "why": WHY, "text": TEXT, "main": main,
                                                      "head": head, "at": host.clock().strftime(STAMP)})
