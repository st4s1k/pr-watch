"""The changes a ticket's session handed the PR's fix session (`pr-watch-ctl.sh change`: handed/ctl.py),
<state_dir>/handed/changes.json:

    {"<repo name>#<number>": {"h1": {"what", "why" (a link or a few words, "" for none), "by" (the session that handed
                                     it), "at", "done" (none while open: {"did", "at", "head" (the PR's head the fix is
                                     staged on), "folder" or "diff" (where it is: bin/fixplace.py), "asked" (the head
                                     the review was asked to read it at), "read" (when it counted as read: done with no new code), "rebased" (the sha of the rebase it did, still local), "pushed" (the push that carried it), "pushed_at")}), "closed" (a newer move replaced it: "replaced by h3"),
                                     "finding" (the finding it rides with: f1)}}}

Ids run h1, h2, … per PR, never reused while the PR is open."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "handed"
PREFIX = "h"                                           # a change's id: h1, h2 (a finding's is f1, a comment's c812)


def path(state_dir):
    return os.path.join(state_dir, FOLDER, "changes.json")


def key_of(repo_name, number):
    return f"{repo_name}#{int(number)}"


def of(state_dir, repo_name, number):
    """{id: change} of one PR, in the order handed."""
    return files.read_tables(path(state_dir)).get(key_of(repo_name, number)) or {}


def open_all(state_dir):
    """{PR key: {id: change}} of every change not done and not closed, whichever PR; PRs with none are left out."""
    found = {}
    for key, changes in files.read_tables(path(state_dir)).items():
        opened = {one: change for one, change in changes.items()
                  if isinstance(change, dict) and not change.get("done") and not change.get("closed")}
        if opened:
            found[key] = opened
    return found


def edit(state_dir, repo_name, number, change):
    """The PR's changes edited by change(changes) under the file's lock; returns what change() gave."""
    where, key = path(state_dir), key_of(repo_name, number)
    os.makedirs(os.path.dirname(where), exist_ok=True)
    with files.locked(where):
        data = files.read_tables(where)
        changes = dict(data.get(key) or {})
        given = change(changes)
        data[key] = changes
        files.write_json(where, {one: kept for one, kept in data.items() if kept})
    return given


def add(state_dir, repo_name, number, what, why, by, at, finding=""):
    """A new open change, riding with `finding` when given; returns its id."""
    def put(changes):
        taken = [int(one[len(PREFIX):]) for one in changes if one[len(PREFIX):].isdigit()]
        new = f"{PREFIX}{max(taken, default=0) + 1}"
        changes[new] = {"what": what, "why": why, "by": by, "at": at, **({"finding": finding} if finding else {})}
        return new
    return edit(state_dir, repo_name, number, put)


def mark(state_dir, repo_name, number, change_id, **done):
    """Fields of a change's "done" set (None: that field goes); False when the change is not there."""
    def put(changes):
        if change_id not in changes:
            return False
        kept = dict(changes[change_id].get("done") or {}, **done)
        changes[change_id] = dict(changes[change_id], done={field: value for field, value in kept.items()
                                                            if value is not None})
        return True
    return edit(state_dir, repo_name, number, put)


def done(state_dir, repo_name, number, change_id, did, at, head, folder="", diff=None, rebased=""):
    """The fix session staged it: what it did, on which head, where (a new word replaces the last), the sha of the
    rebase it made when it made one; False when the change is not there."""
    def put(changes):
        if change_id not in changes:
            return False
        place = {"folder": folder} if folder else {"diff": diff} if diff else {}
        changes[change_id] = dict(changes[change_id], done={"did": did, "at": at, "head": head, **place,
                                                            **({"rebased": rebased} if rebased else {})})
        return True
    return edit(state_dir, repo_name, number, put)


def close(state_dir, repo_name, number, change_ids, why):
    """The open changes among change_ids closed with `why` ("replaced by h3"): no longer waited for, listed settled."""
    def put(changes):
        for change_id in change_ids:
            if change_id in changes and not changes[change_id].get("done"):
                changes[change_id] = dict(changes[change_id], closed=why)
    edit(state_dir, repo_name, number, put)
