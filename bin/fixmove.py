#!/usr/bin/python3
"""After pr-watch pushes a rebase of a PR (Auto-rebase, Rebase now: bin/rebase/), the worktree PR Watch made of the PR
for its fix session (<state_dir>/checkouts/.dev/<repo>-<PR>, bin/devhands.py) moves to the new head, what the session
staged and changed kept, and the session hears it in one line (thread.REBASE, as bin/rebasetell.py's, with the PR's
Auto-fix on). The host's rebase.done point brings each result (hooked before rebasetell's: the worktree moves before
the session hears the rebase).

The worktree and the rebase share pr-watch's one clone, so after the push origin's branch is the new head already:
the session's push with the lease would pass and undo the rebase. So the new base goes into the grants file of each
session of the PR (guard.BASES), and the guard refuses a push not built on it (bin/guard/pushes.py). A later skip of
the PR hands the branch to the session to rebase (a stacked move onto a PR that changed, a PR squash-merged below):
the base goes then, as a push built on something else is what it was asked.

The move: changes stashed, `reset --keep` to the new head, changes applied back with their staging; one that cannot
keep the staging comes back unstaged; one that conflicts stays in the stash, the worktree on the new head, the files
named. A worktree with a commit of its own, on another branch, in the middle of a merge or a rebase is left as it is
and told. Its changes wait in a stash entry kept by its sha: the stash list is shared by every worktree of the clone. Never raises: the rebase is done and kept already.

Why: a fix session on team-repo #107 (2026-10-19, API-4814 · Fixing #107) kept commit 1d428fc with h3 staged after PR
Watch rebased the PR to 1778664: nothing moved its worktree or told it, and its push would have undone the rebase.
"""
import glob
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import files  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
from guard import api as guard  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
from rebase import steps  # noqa: E402
import selfreview  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
POINT = "rebase.done"                                  # the host's point (bin/rebase/outcome.py fires it)
MOVED, UNSTAGED, CONFLICT, LEFT = "moved", "unstaged", "conflict", "left"
UNFINISHED = ("MERGE_HEAD", "rebase-merge", "rebase-apply")
WORDS = {
    MOVED: "pr-watch rebased #{pr}: your worktree {where} is now on the new head {new}. What you had staged and "
           "changed is kept.",
    UNSTAGED: "pr-watch rebased #{pr}: your worktree {where} is now on the new head {new}. What you had changed is "
              "kept, but unstaged now: stage it again.",
    CONFLICT: "pr-watch rebased #{pr}: your worktree {where} is on the new head {new}, but your changes conflict "
              "there in {detail}. Resolve them and stage them, then drop the stash named \"{stash}\" (git stash list).",
    LEFT: "pr-watch rebased #{pr} to {new}; your worktree {where} was left as it is: {detail}. A push of {branch} is "
          "refused until it is built on {main}.",
}


def guard_base(config, repo_name, number, branch, base):
    """The grants files that name what a session may do (guard.grown()) learn `base`, the commit `branch` now sits
    on (None: the entry goes): every file in devgrants/ and the one of each started session of the PR."""
    key = thread.key_of(repo_name, number)
    mine = [devhands.grants_path(config, kept["session"]) for kept in devstart.read(config).values()
            if kept.get("state") == "started" and kept.get("pr") == key and kept.get("session")]
    for path in dict.fromkeys([*glob.glob(os.path.join(config["state_dir"], devhands.GRANTS, "*.json")), *mine]):
        with files.locked(path):                       # two rebases at once each keep their branch's entry
            data = files.read_tables(path)
            bases = {name: sha for name, sha in data.get(guard.BASES, {}).items() if name != branch}
            files.write_json(path, {**data, guard.BASES: {**bases, **({branch: base} if base else {})}})


def stash_name(new):
    return f"pr-watch: before the rebase to {new[:7]}"


def drop(run, saved):
    """The stash entry `saved` (a commit) goes: the list is shared with the clone's other worktrees, so by its place."""
    listed = run("stash", "list", "--format=%H").stdout.split()
    if saved in listed:
        run("stash", "drop", "--quiet", f"stash@{{{listed.index(saved)}}}")


def follow(where, branch, old, new, env):
    """Moves the worktree `where` from `old` to `new`. (MOVED | UNSTAGED | CONFLICT | LEFT, detail), or ("", "")
    when there is nothing to do (no worktree, already on `new`)."""
    if not os.path.exists(os.path.join(where, ".git")):
        return "", ""

    def run(*args):
        return devhands.git(where, *args, env=env)

    def first(done):
        return prwatch.one_line(done.stderr or done.stdout, 160)
    on = run("symbolic-ref", "--short", "HEAD").stdout.strip()
    if on != branch:
        return LEFT, f"it is on {on or 'no branch'}, not on {branch}"
    if any(os.path.exists(os.path.join(where, run("rev-parse", "--git-path", name).stdout.strip()))
           for name in UNFINISHED):
        return LEFT, "a merge or a rebase is not finished there"
    head = run("rev-parse", "HEAD").stdout.strip()
    if head == new:
        return "", ""
    if head != old:
        return LEFT, "it has commits not on GitHub"
    stashed, saved = bool(run("status", "--porcelain", "--untracked-files=no").stdout.strip()), ""
    if stashed:
        done = run("stash", "push", "--quiet", "-m", stash_name(new))
        if done.returncode != 0:
            return LEFT, f"git could not set its changes aside: {first(done)}"
        saved = run("rev-parse", "refs/stash").stdout.strip()
    done = run("reset", "--quiet", "--keep", new)
    if done.returncode != 0:
        if stashed:
            run("stash", "apply", "--index", "--quiet", saved)
            drop(run, saved)
        return LEFT, f"git could not move it: {first(done)}"
    if not stashed:
        return MOVED, ""
    if run("stash", "apply", "--index", "--quiet", saved).returncode == 0:
        drop(run, saved)
        return MOVED, ""
    run("reset", "--quiet", "--hard", new)
    done = run("stash", "apply", "--quiet", saved)
    if done.returncode == 0:
        drop(run, saved)
        return UNSTAGED, ""
    unmerged = run("diff", "--name-only", "--diff-filter=U").stdout.split()
    return CONFLICT, ", ".join(unmerged) or first(done)


def move(config, repo, number, result, now):
    """The hook: after a push of a rebase, the PR's worktree follows it, the guard takes its new base, and the session
    is told. Never raises."""
    try:
        new, repo_name = result.get("newHead"), repo["name"]
        branch = (selfreview.read(config, repo_name, number) or {}).get("branch")
        if branch and result.get("state") == "skipped":
            guard_base(config, repo_name, number, branch, None)
        if result.get("state") != "rebased" or not new or not branch:
            return
        if result.get("main"):
            guard_base(config, repo_name, number, branch, result["main"])
        where = devhands.worktree_path(config, repo_name, number)
        outcome, detail = follow(where, branch, result.get("head"), new, identity(where, repo))
        if not outcome:
            return
        text = WORDS[outcome].format(pr=int(number), where=where, new=new[:7], branch=branch, detail=detail,
                                     main=str(result.get("main"))[:7], stash=stash_name(new))
        prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: worktree {outcome} ({new[:7]}) {detail}")
        if outcome in (CONFLICT, LEFT):
            prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: its fix session's worktree after the rebase: "
                           f"{prwatch.one_line(text, 300)}", repo=repo_name, state_dir=config["state_dir"])
        if myprs.auto_fix_on(config, repo_name, number):
            thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [], text, now,
                       kind=thread.REBASE)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo.get('name')} #{number}: the session's worktree did not follow the "
                       f"rebase: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])


def identity(where, repo):
    """The environment of a stash's commit: the rebase's committer, as the author too (a clone may have no identity)."""
    committer = steps.committer(where, repo)
    return {**committer, **{key.replace("COMMITTER", "AUTHOR"): value for key, value in committer.items()}}


def register(host):
    """Hooks move() to the host's rebase.done point (bin/minesteps.py and bin/rebasenow.py, before rebasetell's)."""
    host.on(POINT, lambda config, repo, number, result: move(config, repo, number, result, host.clock()))
