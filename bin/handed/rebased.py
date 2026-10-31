"""A rebase the fix session reported done (`pr-watch-ctl.sh change-done` on a change that asked for it) while the PR's
head on GitHub is still the one it was done on: the conflict is solved, the push waits (for the session's build). The
card says so (dashboard/mine.py): the conflict row is the fix session's, the Push step names the new sha and when the
build is expected to end, from the last wait between a change done and its push."""
import re
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from handed import store  # noqa: E402
from reviews.api import localgit  # noqa: E402

ASKS = re.compile(r"\brebase\b", re.I)                 # a change that asks for a rebase ("rebase on main, fix the conflicts")


def local_sha(what, folder, head):
    """The sha of the rebase the fix session made in `folder` for a change that asks for one, "" when it asks for none,
    names no folder or has not moved off the PR's head."""
    sha = localgit.tip(folder, "HEAD") if folder and ASKS.search(what or "") else ""
    return "" if sha == head else sha


def last_wait(changes):
    """Seconds from a change done to its push, for the newest push; None when none was pushed with its times."""
    waits = [(done["pushed_at"], clock.since(done["at"], clock.parse_stamp(done["pushed_at"])))
             for done in (change.get("done") or {} for change in changes.values()) if done.get("pushed_at")]
    waited = max(waits, default=(None, None))[1]
    return waited if waited and waited > 0 else None


def of(state_dir, repo_name, number, head, now):
    """{"id", "sha", "at", "by", "ends"} of the newest change that asked for a rebase, done on `head` (the PR's head
    on GitHub now) with a new sha and not pushed, else None. ends: when its push is expected (the stamp it was done at
    plus the last wait), "" when unknown or past."""
    changes = store.of(state_dir, repo_name, number)
    waiting = [(change_id, change) for change_id, change in changes.items()
               if (change.get("done") or {}).get("rebased") not in (None, head)
               and change["done"].get("head") == head and not change["done"].get("pushed")]
    if not waiting:
        return None
    change_id, change = waiting[-1]
    waited = last_wait(changes)
    ends = clock.parse_stamp(change["done"]["at"]) + timedelta(seconds=waited) if waited else None
    return {"id": change_id, "sha": change["done"]["rebased"], "at": change["done"]["at"], "by": change.get("by"),
            "ends": ends.strftime(clock.STAMP) if ends and ends > now else ""}
