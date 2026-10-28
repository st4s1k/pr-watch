"""The rebase of a PR of yours that conflicts with main, in two turns around its conflict session
(bin/conflictsession/). start(): the rebase in a worktree of its own, with git rerere on: a conflict the repo's rerere
cache has seen is replayed and the rebase goes through to its push, no session; any other is left stopped, its files
named. The session solves and stages them; solved() continues the rebase and, when it went through, pushes with a lease
as Auto-rebase does (steps.finish()). A commit after that conflicts again: stopped again. drop() ends it.
Worktree: <state_dir>/checkouts/.conflict/<repo>-<PR>, kept from start() until drop()."""
from __future__ import annotations

import os
import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import clone, localbranch, outcome, steps  # noqa: E402

COPIES = ".conflict"                                   # <state_dir>/checkouts/.conflict/<repo>-<PR>
RERERE = ("-c", "rerere.enabled=true", "-c", "rerere.autoUpdate=true")   # a resolution seen once is replayed
CONTINUE = ("-c", "core.editor=true", "rebase", "--continue")           # no editor for a commit's message
COMMITS = 100                                          # most commits of a PR one rebase continues through

Outcome = Tuple[List[str], Optional[Dict[str, Any]]]   # (the files left to solve, the PR's result once it is done)


def folder(config: Dict[str, Any], repo_name: str, number: int) -> str:
    return os.path.join(config["state_dir"], "checkouts", COPIES, f"{repo_name}-{int(number)}")


def unmerged(copy: str) -> List[str]:
    return git.run(copy, "diff", "--name-only", "--diff-filter=U")[1].split()


def git_path(copy: str, name: str) -> str:
    """The path of `name` in the worktree's git folder."""
    return os.path.join(copy, git.must(copy, "rev-parse", "--git-path", name))


def rebasing(copy: str) -> bool:
    """True while a rebase is stopped in the worktree."""
    return any(os.path.exists(git_path(copy, name)) for name in ("rebase-merge", "rebase-apply"))


def onto(copy: str, fresh: str) -> str:
    """The commit the stopped rebase is on, not main as fetched now (it may have moved meanwhile); `fresh` when the
    rebase does not say."""
    try:
        with open(git_path(copy, "rebase-merge/onto")) as source:
            return source.read().strip() or fresh
    except OSError:
        return fresh


def stage_edits(copy: str) -> None:
    """The session's edits of other files than the conflicted ones (a test it fixed), staged: git refuses to continue
    over them. A conflicted file is never staged here: only the session says it is solved."""
    edited = git.run(copy, "diff", "--name-only", "--diff-filter=MD")[1].split("\n")
    if any(edited):
        git.run(copy, "add", "--", *[path for path in edited if path])


def go(host: Host, config: Dict[str, Any], repo: Dict[str, Any], where: str, copy: str, pr: Dict[str, Any],
       result: Dict[str, Any], review: steps.Review, code: int, out: str, err: str) -> Outcome:
    """What follows a rebase command that returned `code`: files left to solve (stopped, nothing pushed); a rebase that
    rerere settled commit by commit, continued; a failure, a skip; a rebase that went through, finished and kept."""
    env = steps.committer(copy, repo)
    for _ in range(COMMITS):
        files = unmerged(copy)
        if files:
            return files, None
        if not rebasing(copy):
            if code:
                break
            done = steps.finish(host, config, repo, where, copy, pr, result, review)
            outcome.record(host, config, repo, pr["number"], pr["head"], done)
            return [], done
        before = git.must(copy, "rev-parse", "HEAD")
        code, out, err = git.run(copy, *RERERE, *CONTINUE, env=env)
        if code and not unmerged(copy) and git.must(copy, "rev-parse", "HEAD") == before:
            break                                         # not a conflict: nothing moved (a hook, signing)
    git.run(copy, "rebase", "--abort")
    failed = steps.skipped(result, "rebase", f"the rebase failed: {one_line(err or out, 200)}",
                           one_line(err or out, 600))
    outcome.record(host, config, repo, pr["number"], pr["head"], failed)
    return [], failed


def start(host: Host, config: Dict[str, Any], repo: Dict[str, Any], pr: Dict[str, Any], base: str,
          review: steps.Review) -> Outcome:
    """Rebases the PR (pr: {number, head, branch}) on origin/<base> in its worktree, rerere on. (files, None) when it
    stops at conflicts rerere has no answer for (left stopped); ([], result) when it went through and was pushed, or
    was skipped."""
    where, main = clone.prepare(host, config, repo, base)
    result = steps.started(host, main, pr["head"], base)
    refused = localbranch.problem(repo, where, pr["branch"], pr["head"])
    others = [] if refused else steps.foreign(host, repo, pr["number"])
    if refused or others:                             # the safety checks of Auto-rebase's steps 1 and 2
        why, text = refused or ("foreign", f"the branch has commits by {', '.join(others[:3])}")
        skipped = steps.skipped(result, why, text)
        outcome.record(host, config, repo, pr["number"], pr["head"], skipped)
        return [], skipped
    copy = folder(config, repo["name"], pr["number"])
    steps.drop(where, copy)
    os.makedirs(os.path.dirname(copy), exist_ok=True)
    git.must(where, "worktree", "add", "--quiet", "--detach", copy, pr["head"])
    result["oldBase"] = git.must(copy, "merge-base", pr["head"], main)
    code, out, err = git.run(copy, *RERERE, "rebase", "--quiet", main, env=steps.committer(copy, repo))
    return go(host, config, repo, where, copy, pr, result, review, code, out, err)


def solved(host: Host, config: Dict[str, Any], repo: Dict[str, Any], pr: Dict[str, Any], base: str,
           review: steps.Review) -> Outcome:
    """The session staged its resolution: continues the rebase in the worktree start() left (git records the resolution
    for rerere). (files, None) when the next commit conflicts; ([], result) when it went through (pushed with a lease:
    a branch pushed meanwhile is a skip, never overwritten)."""
    where, fresh = clone.prepare(host, config, repo, base)
    copy = folder(config, repo["name"], pr["number"])
    main = onto(copy, fresh)
    result = steps.started(host, main, pr["head"], base)
    result["oldBase"] = git.must(copy, "merge-base", pr["head"], main)
    stage_edits(copy)
    code, out, err = git.run(copy, *RERERE, *CONTINUE, env=steps.committer(copy, repo))
    return go(host, config, repo, where, copy, pr, result, review, code, out, err)


def drop(config: Dict[str, Any], repo_name: str, number: int, where: Optional[str] = None) -> None:
    """The rebase stopped in the worktree is abandoned and the worktree goes."""
    copy = folder(config, repo_name, number)
    if os.path.isdir(copy):
        git.run(copy, "rebase", "--abort")
    steps.drop(where or clone_of(config, repo_name), copy)


def clone_of(config: Dict[str, Any], repo_name: str) -> str:
    """pr-watch's own clone of the repo."""
    return git.clone_folder(config["state_dir"], repo_name)
