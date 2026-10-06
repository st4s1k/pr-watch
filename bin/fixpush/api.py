"""The push by itself feature: once every finding of your PR's private review is settled, your session pushes exactly
the change the review read, with one command (README.md beside it: what it takes, what it gives, the file it owns).
It hooks nothing: the command (bin/pushfixes.py), the threads' turn (bin/threadcarry.py), the card (dashboard/mine.py)
and its switch (dashboard/minethread.py) call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from fixpush import record, words  # noqa: E402

read, of, change, offered, on, stamp, drop = (record.read, record.of, record.change, record.offered, record.on,
                                           record.stamp, record.drop)
offer, message, pushed, held, READY = words.offer, words.message, words.pushed, words.held, words.READY
SAID = "config changed: auto_push of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's


def put(state_dir, repo_name, number, push, by, log):
    """The PR's "push by itself" set, and log(line) for settings.log when it changed; True when it did. Turned on
    again, your session is told the push again (the offer of the work read now is forgotten)."""
    if on(state_dir, repo_name, number) is push:
        return False
    change(state_dir, repo_name, number, {"stay": None if push else True, "offered": None})
    log(SAID.format(repo=repo_name, pr=int(number), old=str(not push).lower(), new=str(push).lower(), by=by))
    return True


def shown(entry, record, head):
    """The card's push line ({"text", "needs"}) for the PR at `head`, its private review `record`: the push made at
    that head, else why the push of the work the review read now was held; None for anything older."""
    local = (record or {}).get("local") or {}
    if (entry.get("pushed") or {}).get("sha") == head:
        return {"text": pushed(entry["pushed"]), "needs": False}
    hold = entry.get("held") or {}
    if hold and hold.get("patch") == local.get("patch") and hold.get("head") == (record or {}).get("head") == head:
        return {"text": held(hold), "needs": bool(hold.get("needs"))}
    return None
