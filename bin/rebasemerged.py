"""A PR of yours built on another PR of yours that merged moves onto main: its base first, then its own commits.

GitHub Enterprise deletes a merged branch but does not move the PR built on it (#153, 2026-10-06: it kept the deleted
base, showed its old head and DIRTY after the push, and got no CI). So at Auto-rebase's turn (bin/rebase.py), each
open PR of yours from a branch of the repo whose base is another branch, which no open PR has and whose newest PR is
yours and merged into the default branch, gets `gh pr edit <n> --base <default branch>` first, once that branch is
gone (one that lives on, such as an integration branch, keeps its PRs). Then rebase.rebase_one moves its own commits
(after the last commit it shares with that PR's last head) onto main, as any Auto-rebase: the same skips, the push
with lease, its review carried over, one PR comment ("#152 merged; rebased on main `20b8045`. This PR's diff is
unchanged."). One already on main gets only the new base. One try per (main head, PR head), as Auto-rebase's; the
PRs built on it follow it (bin/rebasestack.py).
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import rebase  # noqa: E402
import rebasestack  # noqa: E402


def merged_under(repo, pr, default):
    """The PR of yours from this PR's base branch that merged into the default branch: {"number", "head" (its last)},
    or None when an open PR has that branch, none ever had it, or its newest one is someone else's or did not merge
    into the default branch."""
    listed = [other for other in prwatch.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--head", pr["base"],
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


def stranded(repo, mine, default, busy=()):
    """[(pr, the merged PR under it)] of the PRs in `mine` left on the branch of a PR that merged; one GitHub read for
    each PR on a branch no open PR of yours has (none while its private review runs). A read that fails passes the
    PR over until the next check: the repo's other rebases go on."""
    found = []
    for pr in filter(rebase.pushable, mine):
        if not pr.get("base") or pr["base"] == default or rebasestack.base_pr(mine, pr) or int(pr["number"]) in busy:
            continue
        try:
            under = merged_under(repo, pr, default)
        except Exception:                             # GitHub did not answer: the next check asks again
            continue
        if under:
            found.append((pr, under))
    return found


def gone(where, branch):
    """True when origin no longer has `branch` (deleted with the merge), False when it has it, None when git cannot
    tell (the next check asks again)."""
    code, out, _ = rebase.git(where, "ls-remote", "--heads", "origin", f"refs/heads/{branch}")
    return None if code else not out.strip()


def shared_with(where, head, other):
    """The last commit `head` shares with `other` (the merged PR's last head): the PR's own commits come after it.
    None when git does not know `other` (then all that main lacks moves)."""
    if not other:
        return None
    code, out, _ = rebase.git(where, "merge-base", head, other)
    return None if code else out


def move(config, repo, where, pr, under, default, main):
    """Points the PR at the default branch, then rebases it on `main` (the sha of origin/<default>) and pushes it.
    Returns its actions.log line."""
    number, head = int(pr["number"]), pr["head"]
    try:
        prwatch.gh_text(repo["host"], "pr", "edit", str(number), "-R", repo["repo"], "--base", default)
    except RuntimeError as failure:
        why = prwatch.one_line(failure, 200)
        return rebase.record(config, repo, number, head, rebase.skipped(
            rebase.started(main, head, pr["base"]), "base",
            f"#{under['number']} merged, but its base stays {pr['base']}: {why}", detail=why))
    if rebase.on_main(config, repo, where, number, main, head):
        line = f"{repo['name']} PR {number}: base set to {default} after #{under['number']} merged, on it already"
        prwatch.log_action(config["state_dir"], line)
        return line
    result = rebase.rebase_one(config, repo, where, dict(pr, number=number), default, main,
                               upstream=shared_with(where, head, under["head"]),
                               parent={"kind": "merged", "number": under["number"]})
    return rebase.record(config, repo, number, head, result)


def run(config, repo, where, found, default, main, busy, stop):
    """The moves of the turn, one PR after another: the actions.log lines they wrote."""
    said = []
    for pr, under in found:
        number, head = int(pr["number"]), pr["head"]
        if stop():
            break
        if not rebase.ready(config, repo, where, number, main, head, busy):
            continue
        deleted = gone(where, pr["base"])
        if deleted is None:
            continue
        if not deleted:                               # it lives on: asked again once main or the PR moves
            rebase.note_current(config, repo["name"], number, main, head)
            continue
        said.append(move(config, repo, where, pr, under, default, main))
    return said
