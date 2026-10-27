#!/usr/bin/python3
"""A story's dev session that PR Watch started (Auto-fix's, bin/devstart.py) gets a worktree of every PR it is told
about, not only of the one it started for. Before a message about a PR goes to it (bin/threadcarry.py,
bin/threadsender.py), the PR's worktree is made, or one an earlier session left is moved to origin's branch, as its
start makes its own (<state_dir>/checkouts/.dev/<repo>-<PR>, bin/devhands.py); its guard is given that folder and
that branch (<state_dir>/devgrants/<session>.json, read at each call: guard.grown()); and the message's first line
names the folder. That happens once per session and PR: the next messages name the folder given. One that cannot be
made says why there instead, and is tried again at the next check; the message still goes. A session of yours is told as
before: its folders are yours. The worktree of a PR merged or closed goes with its card (devstart.drop()), and so
does what was given for it (drop()); what a session was given goes when it ends (devend.ended()).

Kept in <state_dir>/devgrants/<the id the session was launched with>.json: {"<repo>#<PR>": {"folder", "branch"}
(given), or {"why", "at"} (no worktree could be made)}.

Why: on 2026-10-09 the session Auto-fix started for a story's first PR was told, once that PR merged, the findings of
three more PRs of the story. It had a worktree of the first one's branch only, and kept reading that PR.
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import devstart  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from core import checkround, files  # noqa: E402
from thread import api as thread  # noqa: E402
from tickets import api as tickets  # noqa: E402
from health import api as health  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
WORK = "Work on {repo} #{pr} only in {where}, a worktree of its branch {branch} made for you."
NONE = ("pr-watch could not make a worktree of {branch} for you: {why}. Change nothing of {repo} #{pr} from another "
        "PR's folder.")


def own(config, target):
    """The start of the session Auto-fix started that `target` (a row of Claude Code's session list) is, while it
    runs: its id, or a new id in its window (a /clear); else None."""
    session, window = target.get("session"), target.get("tmux")
    return next((kept for kept in devstart.read(config).values() if health.live(kept) is not False
                 and (session and kept.get("session") == session or window and kept.get("tmux") == window)), None)


def fixer(config, repo_name, number, target):
    """is_fixer() for the PR's ticket's record now (ticketsession.current())."""
    return bool(target) and is_fixer(config, ticketsession.current(config, repo_name, number) or {}, target)


def is_fixer(config, kept, target):
    """True when `target` (a row of Claude Code's session list, or None) is PR Watch's own fixer: the session Auto-fix
    started has the ticket (`kept`: its record) under the target's id, or the target runs as one (own(): also by its
    window, after a /clear gave it a new id). A message to it names only the words it may run (devtell.protocol())."""
    if not target:
        return False
    return kept.get("claimed") == ticketsession.STARTED and kept.get("session") == target.get("session") \
        or bool(own(config, target))


def folder(config, repo_name, number, kept, now, hands=None):
    """(the PR's worktree, its branch) for the session started as `kept`: the one it was started in for its own PR;
    for another PR, the one given to it before, else the worktree made or moved to origin's branch, then given.
    Raises devhands.Refused with why; a refusal is kept, and the worktree tried again at the next check."""
    review, key = selfreview.read(config, repo_name, number) or {}, thread.key_of(repo_name, number)
    if kept.get("pr") == key and kept.get("where"):
        return kept["where"], devhands.branch_of(review)
    grants = devhands.grants_path(config, kept["session"])
    given = files.read_tables(grants).get(key) or {}
    if given.get("folder") and os.path.isdir(given["folder"]):
        return given["folder"], given.get("branch") or devhands.branch_of(review)
    if given.get("why") and not checkround.due(config["state_dir"], given.get("at")):
        raise devhands.Refused(given["why"])
    try:
        branch = devhands.branch_of(review)
        where = (hands or devhands.Hands()).worktree(config, devhands.watched(config, repo_name), number, branch)
    except devhands.Refused as refused:
        files.put_key(grants, key, {"why": str(refused), "at": now.strftime(prwatch.STAMP)})
        raise
    files.put_key(grants, key, {"folder": where, "branch": branch})
    return where, branch


def with_folder(config, repo_name, number, target, text, now=None, hands=None):
    """`text` for `target`, the session told about the PR: for one Auto-fix started, first a line that names the PR's
    worktree (folder()), or why there is none; for any other, as it is. A failure never stops the message."""
    kept = own(config, target)
    if not kept:
        return text
    name = target.get("name") or "its session"
    try:
        where, branch = folder(config, repo_name, number, kept, now or prwatch.clock(), hands)
        return WORK.format(repo=repo_name, pr=int(number), where=where, branch=branch) + "\n\n" + text
    except Exception as failure:
        refused = isinstance(failure, devhands.Refused)
        why = str(failure) if refused else f"it broke: {prwatch.one_line(failure, 160)}"
        if not refused:
            prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: pr-watch could not make a worktree of it for "
                           f"{name}: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                           state_dir=config["state_dir"], repo=repo_name,
                           group=f"worktree {thread.key_of(repo_name, number)}")
    prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: no worktree of it for {name}: {why}")
    branch = (selfreview.read(config, repo_name, number) or {}).get("branch") or "its branch"
    return NONE.format(branch=branch, why=why, repo=repo_name, pr=int(number)) + "\n\n" + text


def grant(config, repo_name, number, target, now=None, hands=None):
    """A session that claimed the PR (bin/claims.py) has its worktree in its guard's grant at once: `target` is the
    session Auto-fix started, or the one on a ticket (a start of My tickets); one of yours is left alone. A failure
    only logs: the next message about the PR tries again."""
    kept = own(config, target) or next((record for record in tickets.started(config["state_dir"]).values()
                                        if target.get("session") and record.get("session") == target["session"]), None)
    if kept:
        try:
            folder(config, repo_name, number, kept, now or prwatch.clock(), hands)
        except Exception as failure:
            prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: no worktree of it for "
                                                    f"{target.get('name') or 'its session'}: "
                                                    f"{prwatch.one_line(failure, 160)}")


def drop(config, keys):
    """What the sessions were given for PRs merged or closed ("<repo>#<PR>") goes; their worktrees go with their cards
    (devstart.drop())."""
    grants = os.path.join(config["state_dir"], devhands.GRANTS)
    for name in sorted(os.listdir(grants)) if os.path.isdir(grants) else []:
        if name.endswith(".json"):
            files.drop_keys(os.path.join(grants, name), keys)
