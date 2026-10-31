#!/usr/bin/python3
"""After pr-watch pushes a rebase of a PR (Auto-rebase, Rebase now: bin/rebase/), the worktree PR Watch made of the PR
for its fix session (<state_dir>/checkouts/.dev/<repo>-<PR>, bin/devhands.py) moves to the new head, what the session
staged and changed kept, and the session hears it in one line (thread.REBASE, as bin/rebasetell.py's, with the PR's
Auto-fix on). The rebase.done point brings each result (hooked before rebasetell's: the worktree moves before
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

Why: a fix session on team-repo #107 (2026-10-19, `<KEY> · Fixing #107`) kept commit 1d428fc with h3 staged after PR
Watch rebased the PR to 1778664: nothing moved its worktree or told it, and its push would have undone the rebase.

A push by anyone else moves it the same way (catch_up(), at each check, from the head the cards read): the story's own
session pushed e1e208d over ebf11b6 on team-repo #107 (2026-10-19) and the PR's fix session stayed on 1d428fc, with
no way to move (no git reset in its list). A worktree on a commit of GitHub's history of the branch moves; one with
a commit of its own is left and told once for each head. A head the worktree itself made (a commit, an amend or a rebase in its reflog) is the
session's own push, though GitHub names your login: no base, no message.

A worktree on a twin of the old head (same files and message, another sha: a commit message amended and undone) is
nothing of its own either: it moves to the new head (team-repo #111, 2026-10-21, left 13 times).
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import files  # noqa: E402
from apppush import api as apppush  # noqa: E402
import devhands  # noqa: E402
import handgrants  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
from rebase import api as rebase  # noqa: E402
import selfreview  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
POINT = "rebase.done"                                  # rebase's point (bin/rebase/outcome.py fires it)
MOVED, UNSTAGED, CONFLICT, LEFT = "moved", "unstaged", "conflict", "left"
UNFINISHED = ("MERGE_HEAD", "rebase-merge", "rebase-apply")
WORDS = {
    MOVED: "pr-watch rebased #{pr} to {new}: your worktree {where} is on it. What you had staged and "
           "changed is kept.",
    UNSTAGED: "pr-watch rebased #{pr} to {new}: your worktree {where} is on it. What you had changed is "
              "kept, but unstaged now: stage it again.",
    CONFLICT: "pr-watch rebased #{pr} to {new}: your worktree {where} is on it, but your changes conflict "
              "there in {detail}. Resolve them and stage them, then drop the stash named \"{stash}\" (git stash list).",
    LEFT: "pr-watch rebased #{pr} to {new}; your worktree {where} was left as it is: {detail}. A push of {branch} is "
          "refused until it is built on {main}.",
}
PUSHED = {                                             # a push by someone else (catch_up)
    MOVED: "#{pr} moved to {new} (pushed by {who}); your changes are kept.",
    UNSTAGED: "#{pr} moved to {new} (pushed by {who}); your changes are kept, but unstaged now: stage them again.",
    CONFLICT: "#{pr} moved to {new} (pushed by {who}); your changes are kept in the stash: {detail}. Resolve them and "
              "stage them, then drop the stash named \"{stash}\" (git stash list).",
    LEFT: "#{pr} is now at {new} (pushed by {who}); your worktree {where} was left as it is: {detail}. A push of "
          "{branch} may undo that push; build on {new} first.",
}
SEEN = "fixmove-seen.json"                             # {"<repo>#<PR>": {"head": the head the last check read}}
TOLD = "fixmove-told.json"                              # {"<repo>#<PR>": {"head": the head a LEFT was told for}}


def stash_name(new, why="the rebase to"):
    return f"pr-watch: before {why} {new[:7]}"


def drop(run, saved):
    """The stash entry `saved` (a commit) goes: the list is shared with the clone's other worktrees, so by its place."""
    listed = run("stash", "list", "--format=%H").stdout.split()
    if saved in listed:
        run("stash", "drop", "--quiet", f"stash@{{{listed.index(saved)}}}")


def unfinished(where, env=None):
    """True while a merge or a rebase is not finished in the worktree `where` (its HEAD is then on no branch)."""
    return any(os.path.exists(os.path.join(where, devhands.git(where, "rev-parse", "--git-path", name, env=env)
                                           .stdout.strip())) for name in UNFINISHED)


def follow(where, branch, old, new, env, why="the rebase to"):
    """Moves the worktree `where` from `old` to `new` (old None: from the commit it sits on, when `new` builds on it).
    (MOVED | UNSTAGED | CONFLICT | LEFT, detail), or ("", "") when there is nothing to do (no worktree, already on
    `new`)."""
    if not os.path.exists(os.path.join(where, ".git")):
        return "", ""

    def run(*args):
        return devhands.git(where, *args, env=env)

    def first(done):
        return prwatch.one_line(done.stderr or done.stdout, 160)
    if unfinished(where, env):
        return LEFT, "a merge or a rebase is not finished there"
    on = run("symbolic-ref", "--short", "HEAD").stdout.strip()
    if on != branch:
        return LEFT, f"it is on {on or 'no branch'}, not on {branch}"
    head = run("rev-parse", "HEAD").stdout.strip()
    if head == new:
        return "", ""
    def same(a, b, what):
        """True when commits `a` and `b` are the same by `what` (a tree or a message): a twin has another sha only."""
        one = run("show", "--no-patch", f"--format={what}", a).stdout
        return bool(one) and one == run("show", "--no-patch", f"--format={what}", b).stdout
    same_patch = same(head, new, "%T")
    twin_of_old = bool(old) and same(head, old, "%T") and same(head, old, "%B")
    if head != old and not same_patch and not twin_of_old and (old or run("merge-base", "--is-ancestor", head, new).returncode != 0):
        return LEFT, "it has commits not on GitHub"
    stashed, saved = bool(run("status", "--porcelain", "--untracked-files=no").stdout.strip()), ""
    if stashed:
        done = run("stash", "push", "--quiet", "-m", stash_name(new, why))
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
            handgrants.guard_base(config, repo_name, number, branch, None)
        if result.get("state") != "rebased" or not new or not branch:
            return
        if result.get("main"):
            handgrants.guard_base(config, repo_name, number, branch, result["main"])
        where = devhands.worktree_path(config, repo_name, number)
        outcome, detail = follow(where, branch, result.get("head"), new, identity(where, repo))
        if outcome:
            fields = dict(where=where, branch=branch, detail=detail, main=str(result.get("main"))[:7],
                          stash=stash_name(new))
            tell(config, repo_name, number, outcome, WORDS[outcome].format(pr=int(number), new=new[:7], **fields),
                 new, detail, now, "after the rebase")
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo.get('name')} #{number}: the session's worktree did not follow the "
                       f"rebase: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])
    finally:
        apppush.after_rebase(prwatch.HOST, pushfixes.PUSH_TOP, config, repo["name"], number, result, now)   # after the worktree followed


def tell(config, repo_name, number, outcome, text, new, detail, now, when):
    """The move's result: one line in actions.log, a warning for a conflict or a worktree left, and the session
    hears `text` (with the PR's Auto-fix on)."""
    prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: worktree {outcome} ({new[:7]}) {detail}")
    if outcome in (CONFLICT, LEFT):
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: its fix session's worktree {when}: "
                       f"{prwatch.one_line(text, 300)}", repo=repo_name, state_dir=config["state_dir"])
    if myprs.auto_fix_on(config, repo_name, number):
        thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [], text, now,
                   kind=thread.REBASE)


def catch_up(config, repo, mine, now):
    """At each check: a PR of yours (the cards' "mine": number, head, branch) whose head moved by a push, with its
    fix session's worktree on an older commit of the branch: the worktree follows, the guard takes the head as the
    base, the session hears it. A head the last check read already is no push (a retarget changes the base only):
    nothing moves, no base is written, nobody is told. A worktree left is told once for each head. Never raises."""
    repo_name, path = repo["name"], os.path.join(config["state_dir"], TOLD)
    seen_path = os.path.join(config["state_dir"], SEEN)
    for pr in mine:
        try:
            number, new, branch = pr["number"], pr.get("head"), pr.get("branch")
            where = devhands.worktree_path(config, repo_name, number)
            if not (new and branch and os.path.exists(os.path.join(where, ".git"))):
                continue
            fetched = devhands.git(where, "fetch", "--quiet", "origin", branch)
            if fetched.returncode == 0:                # the cards can hold a head older than the branch's (a rebase just pushed)
                new = devhands.git(where, "rev-parse", "FETCH_HEAD").stdout.strip() or new
            key = f"{repo_name}#{int(number)}"
            seen = files.read_tables(seen_path)
            before = (seen.get(key) or {}).get("head")
            if before == new:                   # the same head as at the last check: a retarget, no push
                continue
            files.write_json(seen_path, {**seen, key: {"head": new}})
            if made_here(where, new):
                continue                       # the session's own push: sessions push under your login
            env = identity(where, repo)
            if unfinished(where, env):
                continue                       # a handed rebase or a merge is running: its session knows
            outcome, detail = follow(where, branch, before, new, env, "the push to")
            told = files.read_tables(path)
            if not outcome or (outcome == LEFT and (told.get(key) or {}).get("head") == new):
                continue
            if outcome != LEFT:
                handgrants.guard_base(config, repo_name, number, branch, new)
            who = devhands.git(where, "log", "-1", "--format=%an", new).stdout.strip() or "someone"
            fields = dict(where=where, branch=branch, detail=detail, who=who, stash=stash_name(new, "the push to"))
            tell(config, repo_name, number, outcome, PUSHED[outcome].format(pr=int(number), new=new[:7], **fields),
                 new, detail, now, "after a push")
            if outcome == LEFT:
                files.write_json(path, {**told, key: {"head": new}})
        except Exception as failure:
            prwatch.report(SOURCE, "warning", f"{repo_name} #{pr.get('number')}: the session's worktree did not follow "
                           f"the push: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                           state_dir=config["state_dir"])


def made_here(where, sha):
    """True when the worktree's HEAD was on `sha` by a commit, an amend or a rebase of the session (not by a reset,
    which is how a move to someone else's head looks)."""
    log = devhands.git(where, "reflog", "show", "--format=%H %gs", "HEAD").stdout.splitlines()
    return any(line.startswith(sha) and not line.split(" ", 1)[1].startswith("reset:") for line in log)


def identity(where, repo):
    """The environment of a stash's commit: the rebase's committer, as the author too (a clone may have no identity)."""
    committer = rebase.committer(where, repo)
    return {**committer, **{key.replace("COMMITTER", "AUTHOR"): value for key, value in committer.items()}}


def catch_up_all(config, now):
    """The check's turn: catch_up() for each repo, from the cards this check wrote (a repo not read well: left)."""
    cards = files.read_tables(os.path.join(config["state_dir"], "dashboard-cards.json")).get("repos") or {}
    for repo in config.get("repos") or []:
        found = cards.get(repo["name"]) or {}
        if found.get("error") or found.get("stale"):
            continue
        catch_up(config, repo, found.get("mine") or [], now)


def register(host):
    """Hooks move() to the rebase.done point (bin/minesteps.py and bin/rebasenow.py, before rebasetell's), and
    catch_up_all() to check."""
    host.on(POINT, lambda config, repo, number, result: move(config, repo, number, result, host.clock()))
    host.on("check", lambda config, state_dir, at: catch_up_all(config, host.clock()))
