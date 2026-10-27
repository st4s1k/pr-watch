"""The Auto-push feature: once every finding of your PR's private review is settled, pr-watch tells your session to push
the fixes, folded into the PR's one commit, and checks the push (README.md beside it: what it takes, what it gives, the
file it owns). It hooks nothing: the offer (bin/pushfixes.py), the push seen (bin/pushseen.py), the threads' turn
(bin/threadcarry.py), the card and the title's Enable Auto-push (dashboard/mine.py) and its switch
(dashboard/minethread.py) call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from fixpush import record, words  # noqa: E402

read, of, change, offered, on, stamp, drop = (record.read, record.of, record.change, record.offered, record.on,
                                           record.stamp, record.drop)
offer, replies, pushed, held, READY = words.offer, words.replies, words.pushed, words.held, words.READY
net_retry, NET_RETRY = words.net_retry, words.NET_RETRY    # what a fix session is told once GitHub answers again
nothing_to_push = words.nothing_to_push                  # what a fix with no file of the repo is told
PUSH_NOTE = words.PUSH_NOTE                              # the line a fix session's push note starts with
ONE_COMMIT, THREADS = words.ONE_COMMIT, words.THREADS   # how a fix is pushed; what your session does with the threads
SAID = "config changed: auto_push of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's
ENABLE_OFF = "Push is off, in My PRs' flow under its title"   # why a PR's Auto-push does not turn while it is off


def enabled(config):
    """auto_push.on, Push in My PRs' flow: on unless turned off. Off, no PR's Auto-push shows, your session is not
    told to push and the settled fixes stay staged; each PR's own is kept for when it is on again (its switch, the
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
    """The card's push line ({"text", "needs"}, a push made also its "sha" and "ids") for the PR at `head`, its private review `record`: the push made at
    that head, else why your session was not told to push the work the review read now; None for anything older."""
    local = (record or {}).get("local") or {}
    if (entry.get("pushed") or {}).get("sha") == head:
        made = entry["pushed"]
        return {"text": pushed(made), "needs": False, "sha": made["sha"], "ids": list(made.get("ids") or [])}
    hold = entry.get("held") or {}
    if hold and hold.get("patch") == local.get("patch") and hold.get("head") == (record or {}).get("head") == head:
        return {"text": held(hold), "needs": bool(hold.get("needs"))}
    return None
