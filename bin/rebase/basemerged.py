"""A PR of yours built on another PR of yours that merged moves onto main: its base first, then its own commits.

GitHub Enterprise deletes a merged branch but does not move the PR built on it (#153, 2026-10-06: it kept the deleted
base, showed its old head and DIRTY after the push, and got no CI). So at Auto-rebase's turn (auto.py), each open PR
of yours from a branch of the repo whose base is another branch, which no open PR has and whose newest PR is yours
and merged into the default branch, gets `gh pr edit <n> --base <default branch>` first, once that branch is gone (one
that lives on, such as an integration branch, keeps its PRs). Then steps.rebase_one moves its own commits (after the
last commit it shares with that PR's last head) onto main, as any Auto-rebase: the same skips, the push with lease,
its review carried over, one PR comment ("#152 merged; rebased on main `20b8045`. This PR's diff is unchanged."). One
already on main gets only the new base (the host's rebase.done point hears that too, as "current"). Each PR logs "below merged" in the stack table
(stackstates.py), then its result, or "kept" for a branch that lives on. One try per (main
head, PR head), as Auto-rebase's; the PRs built on it follow it (stack.py).
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import outcome, stack, stackstates, steps  # noqa: E402


def merged_under(host, repo, pr, default):
    """The PR of yours from this PR's base branch that merged into the default branch: {"number", "head" (its last)},
    or None when an open PR has that branch, none ever had it, or its newest one is someone else's or did not merge
    into the default branch."""
    listed = [other for other in host.github.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--head", pr["base"],
                                                "--state", "all", "--limit", "10", "--json",
                                                "number,state,author,headRefOid,baseRefName,isCrossRepository") or []
              if not other.get("isCrossRepository")]
    if not listed or any(other.get("state") == "OPEN" for other in listed):
        return None
    newest = max(listed, key=lambda other: int(other["number"]))
    if newest.get("state") != "MERGED" or newest.get("baseRefName") != default or \
            (newest.get("author") or {}).get("login") != repo["me"]:
        return None
    return {"number": int(newest["number"]), "head": newest.get("headRefOid")}


def stranded(host, repo, mine, default, busy=()):
    """[(pr, the merged PR under it)] of the PRs in `mine` left on the branch of a PR that merged; one GitHub read for
    each PR on a branch no open PR of yours has (none while its private review runs). A read that fails passes the
    PR over until the next check: the repo's other rebases go on."""
    found = []
    for pr in filter(stack.pushable, mine):
        if not pr.get("base") or pr["base"] == default or stack.base_pr(mine, pr) or int(pr["number"]) in busy:
            continue
        try:
            under = merged_under(host, repo, pr, default)
        except Exception:                             # GitHub did not answer: the next check asks again
            continue
        if under:
            found.append((pr, under))
    return found


def gone(where, branch):
    """True when origin no longer has `branch` (deleted with the merge), False when it has it, None when git cannot
    tell (the next check asks again)."""
    code, out, _ = git.run(where, "ls-remote", "--heads", "origin", f"refs/heads/{branch}")
    return None if code else not out.strip()


def shared_with(where, head, other):
    """The last commit `head` shares with `other` (the merged PR's last head): the PR's own commits come after it.
    None when git does not know `other` (then all that main lacks moves)."""
    if not other:
        return None
    code, out, _ = git.run(where, "merge-base", head, other)
    return None if code else out


def move(host, config, repo, where, pr, under, default, main, review):
    """Points the PR at the default branch, then rebases it on `main` (the sha of origin/<default>) and pushes it.
    Returns its actions.log line."""
    number, head = int(pr["number"]), pr["head"]
    try:
        host.github.gh_text(repo["host"], "pr", "edit", str(number), "-R", repo["repo"], "--base", default)
    except RuntimeError as failure:
        why = one_line(failure, 200)
        stackstates.log(config["state_dir"], repo["name"], number, "skipped", stackstates.APP,
                        f"{repo['name']}#{under['number']} merged · its base stays {pr['base']} · owner you")
        return outcome.record(host, config, repo, number, head, steps.skipped(
            steps.started(host, main, head, pr["base"]), "base",
            f"#{under['number']} merged, but its base stays {pr['base']}: {why}", detail=why))
    if outcome.on_main(host, config, repo, where, number, main, head):
        line = f"{repo['name']} PR {number}: base set to {default} after #{under['number']} merged, on it already"
        host.log(config["state_dir"], line)
        outcome.done(host, config, repo, number, dict(steps.started(host, main, head, default), state="current",
                                                      parent={"kind": "merged", "number": under["number"]}))
        return line
    result = steps.rebase_one(host, config, repo, where, dict(pr, number=number), default, main, review,
                              upstream=shared_with(where, head, under["head"]),
                              parent={"kind": "merged", "number": under["number"]})
    return outcome.record(host, config, repo, number, head, result)


def run(host, config, repo, where, found, default, main, busy, stop, review):
    """The moves of the turn, one PR after another: the actions.log lines they wrote."""
    said = []
    for pr, under in found:
        number, head = int(pr["number"]), pr["head"]
        if stop():
            break
        if not outcome.ready(host, config, repo, where, number, main, head, busy):
            continue
        deleted = gone(where, pr["base"])
        if deleted is None:
            continue
        below = f"{repo['name']}#{under['number']} merged"
        stackstates.log(config["state_dir"], repo["name"], number, "below merged", stackstates.CHECK, f"{below} · owner app")
        if not deleted:                               # it lives on: asked again once main or the PR moves
            stackstates.log(config["state_dir"], repo["name"], number, "kept", stackstates.APP,
                            f"{below}, its branch lives on · owner nobody")
            outcome.note_current(host, config, repo["name"], number, main, head)
            continue
        said.append(move(host, config, repo, where, pr, under, default, main, review))
    return said
