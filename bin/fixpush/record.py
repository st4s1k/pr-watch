"""Each PR's Auto-push, <state_dir>/fixpush.json: its switch, what pr-watch told your session, the push it saw and
why your session was not told.

    {"<repo>#<PR>": {"stay": true, "offered": "<patch id>", "pushed": {"sha", "ids", "from", "at"},
                     "held": {"why", "needs", "patch", "head", "at"},
                     "netFailed": {"what", "at"}}}

stay: the PR's "Auto-push" turned off (on unless turned off: no key). offered: the patch id of the work the review
read when pr-watch told your session to push it (once per patch; forgotten when the switch flips). pushed: your
session's push of that work, as pr-watch saw it (sha), the fixes it carried (ids) and the head it went on (from).
held: why your session was not told (your checkout is not on the PR's branch, or has changes the review did not
read; needs: you decide), shown while the review's read is that patch at that head; it goes once the checkout is
clear. netFailed: the step of a fix session that failed on the network (what: push, replies or description), kept until
the health check is green and the session is told again (bin/fixpush/netfail.py). A hold written before pr-watch stopped pushing may still have "tree"."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.clock import STAMP  # noqa: E402
from thread.api import key_of  # noqa: E402

FILE = "fixpush.json"                                  # in the state folder


def path(state_dir):
    return os.path.join(state_dir, FILE)


def read(state_dir):
    """{"<repo>#<PR>": its entry}; {} when there is none, or the file does not read."""
    return files.read_tables(path(state_dir))


def of(state_dir, repo_name, number):
    return read(state_dir).get(key_of(repo_name, number)) or {}


def change(state_dir, repo_name, number, changes):
    """One PR's entry updated with `changes` (None removes a field), under the file's lock; an entry left empty goes."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        kept = {name: value for name, value in {**(data.get(key) or {}), **changes}.items() if value is not None}
        data.pop(key, None)
        files.write_json(path(state_dir), {**data, **({key: kept} if kept else {})})


def offered(state_dir, repo_name, number, patch):
    """Your session is told the push of this work once: True when it was not yet (now it is, under the file's lock:
    two turns at once tell it once)."""
    with files.locked(path(state_dir)):
        data, key = read(state_dir), key_of(repo_name, number)
        if not patch or (data.get(key) or {}).get("offered") == patch:
            return False
        files.write_json(path(state_dir), {**data, key: {**(data.get(key) or {}), "offered": patch}})
    return True


def on(state_dir, repo_name, number, kept=None):
    """True unless the PR's "Auto-push" was turned off (kept: read(), when several PRs are asked at once)."""
    return not ((read(state_dir) if kept is None else kept).get(key_of(repo_name, number)) or {}).get("stay")


def stamp(at):
    return at.strftime(STAMP)


def drop(state_dir, keys):
    """The entries of these PRs ("<repo>#<PR>": merged or closed) go. Returns the keys dropped."""
    return files.drop_keys(path(state_dir), keys)
