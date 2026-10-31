"""The Auto-push feature: once every finding of your PR's private review is settled and your session said its fixes are
staged, PR Watch pushes them, folded into the PR's one commit (README.md beside it: what it takes, what it gives, the
file it owns). It hooks nothing: the push (bin/pushfixes.py, bin/apppush/), the push seen (bin/pushseen.py), the threads' turn
(bin/threadcarry.py), the card and the title's Auto-push (dashboard/mine.py) and its switch
(dashboard/minethread.py) call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import moved  # noqa: E402
from fixpush import others, record, words  # noqa: E402

MODULES = ("netfail", "nopush")                        # loaded at first use (core/moved.py): they reach the threads
__getattr__ = moved.reach(__name__, MODULES)

read, of, change, claim_staged, on, stamp, drop = (record.read, record.of, record.change, record.claim_staged,
                                                   record.on, record.stamp, record.drop)
replies, pushed, held, READY = words.replies, words.pushed, words.held, words.READY
foreign, waits = words.foreign, words.waits           # the card's lines: ids of another PR, the branch held by another job
other_comments = others.of                             # the comments of other PRs a change came under, as items
net_retry, NET_RETRY = words.net_retry, words.NET_RETRY    # what a fix session is told once GitHub answers again
staged, nothing_to_push = words.staged, words.nothing_to_push                  # what a fix with no file of the repo is told
PUSH_NOTE = words.PUSH_NOTE                              # the line a fix session's push note starts with
ONE_COMMIT, THREADS = words.ONE_COMMIT, words.THREADS   # how a fix is pushed; what your session does with the threads
SAID = "config changed: auto_push of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's
ENABLE_OFF = "Push is off, in My PRs' flow under its title"   # why a PR's Auto-push does not turn while it is off


def enabled(config):
    """auto_push.on, Push in My PRs' flow: on unless turned off. Off, no PR's Auto-push shows, nothing is
    pushed and the settled fixes stay staged; each PR's own is kept for when it is on again (its switch, the
    "stay" key)."""
    return (config.get("auto_push") or {}).get("on") is not False


def put(state_dir, repo_name, number, push, by, log):
    """The PR's Auto-push set, and log(line) for settings.log when it changed; True when it did. Turned on
    again, your session is told the push again (the offer of the work read now is forgotten)."""
    if on(state_dir, repo_name, number) is push:
        return False
    change(state_dir, repo_name, number, {"stay": None if push else True, "offered": None})
    log(SAID.format(repo=repo_name, pr=int(number), old=str(not push).lower(), new=str(push).lower(), by=by))
    return True


def shown(entry, record, head):
    """The card's push line ({"text", "needs"}, a push made also its "sha", "ids" and "others") for the PR at `head`, its private
    review `record`: the push made at that head, else why PR Watch did not push the work the review read now, or that the
    branch is held by another job, or the ids of another PR a change came under; None for anything older."""
    local = (record or {}).get("local") or {}
    if (entry.get("pushed") or {}).get("sha") == head:
        made = entry["pushed"]
        return {"text": pushed(made), "needs": False, "sha": made["sha"], "ids": list(made.get("ids") or []),
                "others": list(made.get("others") or [])}
    hold = entry.get("held") or {}
    if hold and hold.get("patch") == local.get("patch") and hold.get("head") == (record or {}).get("head") == head:
        return {"text": held(hold), "needs": bool(hold.get("needs"))}
    if entry.get("staged") and entry.get("waits"):
        return {"text": waits(entry["waits"]), "needs": False}
    return {"text": entry["foreign"], "needs": False} if entry.get("foreign") else None
