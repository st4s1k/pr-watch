"""Auto-push (bin/fixpush/): once every finding of your PR's private review is settled (fixed and checked by the review
on the staged change, or agreed not a problem) and every teammate's open comment too (your session said it fixed, the
review read since, or not changed: bin/pushready.py), with Enable Auto-push and the PR's Auto-fix and Auto-push on,
pr-watch tells your session once per work the review read to push the fixes, folded into the PR's one commit and
force-pushed with a lease on the old head, not added as a second commit (offer(), from the threads' turn:
bin/threadcarry.py; ready() and hint(), at its prompt: bin/threadhint.py). Its own rules write the commit message and
any PR comment: the message names each fix with its few words, and no commit message and no git command. pr-watch never
commits or pushes; it checks the push (bin/pushseen.py). Your session is not told, and the card says why (it needs your
call), while your checkout is not on the PR's branch or its change over the head reviewed is not the one the review
read, or, for PR Watch's own session, while your own checkout has work on the branch not on GitHub (bin/devsession/fixhold.py);
once it is clear, the hold goes and your session is told. Once told, the checkout is your session's: nothing holds
it any more."""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
from devsession.api import devsession  # noqa: E402
from myprs.api import difflines  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import pushready  # noqa: E402
import selfreview  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from fixpush import nopush  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FIX_OFF, PUSH_OFF = "its Auto-fix is off on its My PRs card", "its Auto-push is off on its My PRs card"   # off()


class Held(Exception):
    """Why your session is not told to push: something in your checkout that only you can clear."""


def active(config, repo_name, number):
    """True when your session pushes the settled fixes itself: Enable Auto-push on, the PR's Auto-fix, and its
    Auto-push."""
    return off(config, repo_name, number) is None


def off(config, repo_name, number):
    """The switch that keeps your session from pushing the settled fixes, in words that say where it is; None when
    all three are on."""
    if not fixpush.enabled(config):
        return fixpush.ENABLE_OFF
    if not myprs.auto_fix_on(config, repo_name, number):
        return FIX_OFF
    return None if fixpush.on(config["state_dir"], repo_name, number) else PUSH_OFF


def held_now(config, repo_name, number, record):
    """The hold of the work the review read now, at its head, or None."""
    hold, record = fixpush.of(config["state_dir"], repo_name, number).get("held") or {}, record or {}
    local = record.get("local") or {}
    return hold if hold and hold.get("patch") == local.get("patch") and hold.get("head") == record.get("head") \
        else None


def pushable(config, repo_name, number, record):
    """The ids your session may push now: its Auto-push on, every finding settled, no hold of this work; else []."""
    if not active(config, repo_name, number):
        return []
    ids, why = pushready.settled(config, repo_name, number, record or {})
    return [] if why or held_now(config, repo_name, number, record) else ids


def told_already(config, repo_name, number, record):
    """True once your session was told to push the work the review read now, with no hold of it: from then on the
    checkout is your session's while it pushes (its own commit, a fold, a rebase hold nothing)."""
    patch = ((record or {}).get("local") or {}).get("patch")
    return bool(patch) and fixpush.of(config["state_dir"], repo_name, number).get("offered") == patch \
        and not held_now(config, repo_name, number, record)


def ready(config, repo_name, number, record, now):
    """The ids the hook at your session's prompt may tell: checked() until your session was told, pushable() after
    (no look at the checkout, no git at each prompt)."""
    if told_already(config, repo_name, number, record):
        return pushable(config, repo_name, number, record)
    if localreview.current(record) and nopush.settle(config, repo_name, number, record, now,
                                                     active(config, repo_name, number)):
        return []                                         # a fix with no file of the repo: nothing to push
    return checked(config, repo_name, number, record, now)


def checked(config, repo_name, number, record, now):
    """The ids your session may be told to push, after a look at your checkout: one in the way holds them (hold());
    once it is clear, the hold goes, with the offer it may carry (a hold the old push-fixes wrote before v1.109.0), so
    your session is told. [] while not everything is settled, or held."""
    if not active(config, repo_name, number):
        return []
    ids, why = pushready.settled(config, repo_name, number, record or {})
    if why:
        return []
    try:
        check_tree(record)
        check_your_checkout(config, repo_name, number, record)
    except Held as held:
        hold(config, repo_name, number, record, str(held), now)
        return []
    if held_now(config, repo_name, number, record):
        fixpush.change(config["state_dir"], repo_name, number, {"held": None, "offered": None})
    return ids


def hold(config, repo_name, number, record, why, now):
    """Your session not told: why, under the findings and as a call (notified once); written again only when the
    reason changed."""
    if (held_now(config, repo_name, number, record) or {}).get("why") == why:
        return
    fixpush.change(config["state_dir"], repo_name, number, {"held": {
        "why": why, "needs": True, "patch": record["local"]["patch"], "head": record["head"],
        "at": fixpush.stamp(now)}})
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: your session was not told to push the review "
                                            f"fixes: {why}")
    needsyou.announce(config, repo_name, number)


def told(config, repo_name, number, record, ids):
    """What tells your session to push them: each fix with its few words, and how pr-watch checks the push."""
    return fixpush.offer(pushready.fixes(config, repo_name, number, record, ids))


def hint(config, repo_name, number, record, ids):
    """told(), for the hook at your session's prompt, the offer of this work kept as offer() keeps it (bin/pushseen.py
    records only a push your session was told to make)."""
    fixpush.offered(config["state_dir"], repo_name, number, record["local"]["patch"])
    return told(config, repo_name, number, record, ids)


def offer(config, repo_name, number, now):
    """The threads' turn: once every finding of the PR is settled, your session is told to push them, once per work
    the review read (its patch id); a fix that changes no file of the repo is done instead and needs no push
    (bin/fixpush/nopush.py). True when it was told now; never raises (the turn goes on)."""
    try:
        record = selfreview.read(config, repo_name, number) or {}
        if not localreview.current(record):
            return False
        if nopush.settle(config, repo_name, number, record, now, active(config, repo_name, number)):
            return True                                   # a fix with no file of the repo: nothing to push
        if told_already(config, repo_name, number, record):
            return False
        ids = checked(config, repo_name, number, record, now)
        if not ids or not fixpush.offered(config["state_dir"], repo_name, number, record["local"]["patch"]):
            return False
        thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, ids,
                   told(config, repo_name, number, record, ids), now, kind=thread.PUSH)
        return True
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: your session was not told to push the settled "
                       f"fixes: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo_name)
        return False


def card(config, repo_name, number, record, head):
    """The My PRs card's part: {"on": the PR's Auto-push (None while Enable Auto-push is off: no switch; the card
    greys it while the PR's Auto-fix is off), "ready": your session may push them now (pushable()), "line":
    fixpush.shown() (pushed, or why not)}."""
    on = fixpush.on(config["state_dir"], repo_name, number) if fixpush.enabled(config) else None
    return {"on": on, "ready": bool(pushable(config, repo_name, number, record or {})),
            "line": fixpush.shown(fixpush.of(config["state_dir"], repo_name, number), record, head)}


def top(debates, push, open_items=0):
    """The card's debates (settle's card()) with its first line saying your session pushes them while it may
    (push: card()'s), not "ready to push", which asks your push. While something else is open on the card
    (open_items: teammates' comments, handed changes, a conflict) neither is said: it is not all agreed."""
    if open_items:
        return dict(debates, top="")
    return dict(debates, top=fixpush.READY) if push["ready"] else debates


def patch_of(folder, *args):
    """The patch id of `git diff <args>` in the checkout, as the review's read takes it ("" for no change)."""
    code, diff = localreview.git(folder, *localreview.DIFF, *args)
    return "" if code else localreview.patch_id(folder, diff)


def in_the_way(folder, head, local):
    """Held, naming the files whose change is not the one the review read."""
    code, diff = localreview.git(folder, *localreview.DIFF, head)
    found = {} if code else difflines.changed(diff)
    read = local.get("lines") or {}
    names = sorted(name for name in set(found) | set(read) if found.get(name) != read.get(name))
    return Held("changes the review did not read are in " + (", ".join(names) if names else folder)
                + ": put them away, or let the review read them")


def check_your_checkout(config, repo_name, number, record):
    """While PR Watch's own session has the PR (bin/takeover.py: fixing()), your own checkout with work on the PR's
    branch not on GitHub holds its push (bin/devsession/fixhold.py). Raises Held."""
    from devsession.api import fixhold  # here: only a push PR Watch's own session makes needs it
    import takeover
    why = takeover.fixing(config, repo_name, number) and fixhold.problem(config, repo_name, record)
    if why:
        raise Held(fixhold.PUSH.format(why=why))


def check_tree(record):
    """The checkout on the PR's branch, its change over the head reviewed the one the review read (committed or not:
    the commit is your session's). Raises Held. The diff your session sent with its reply has no checkout pr-watch
    knows: nothing to look at."""
    local, head, branch = record["local"], record["head"], record.get("branch") or ""
    folder = local.get("folder") or ""
    if folder == localreview.SENT:
        return
    if devsession.branch_of(folder) != branch:
        raise Held(f"{folder} is not on the PR's branch {branch} any more")
    if patch_of(folder, head) != local["patch"]:
        raise in_the_way(folder, head, local)
