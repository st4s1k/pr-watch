"""Each check session's record, <state_dir>/checksessions.json.

    {"<repo>#<PR>": {"key": "<head7>@<check name>", "check", "state": "starting" | "waits" | "started" | "staged" |
                     "call", "name", "session", "branch", "where", "at", "why"}}

key: the failure it is for (the PR's head and the check), at: the stamp of the state, why: the card's words for
"waits", "staged" and "call"."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, tmux  # noqa: E402
from thread.api import key_of  # noqa: E402

FILE = "checksessions.json"                            # in the state folder
ON_IT = ("starting", "started")                        # the states in which a session has the check
STARTING = timedelta(minutes=20)                       # a start not done by then is over (its process died)


def path(state_dir):
    return os.path.join(state_dir, FILE)


def of(state_dir, repo_name, number):
    """The PR's record, {} for none."""
    return files.read_tables(path(state_dir)).get(key_of(repo_name, number)) or {}


def put(state_dir, repo_name, number, value):
    """The PR's record replaced by `value` (None: it goes), under the file's lock."""
    files.put_key(path(state_dir), key_of(repo_name, number), value)


def change(state_dir, repo_name, number, fields):
    """The PR's record with `fields` set, under the file's lock; returns it."""
    key = key_of(repo_name, number)
    with files.locked(path(state_dir)):
        data = files.read_tables(path(state_dir))
        kept = {**(data.get(key) or {}), **fields}
        files.write_json(path(state_dir), {**data, key: kept})
    return kept


def everything(state_dir):
    """{"<repo>#<PR>": record} of every PR."""
    return files.read_tables(path(state_dir))


def drop(state_dir, keys):
    """The records of these PRs ("<repo>#<PR>") go."""
    return files.drop_keys(path(state_dir), keys)


def on_it(state_dir, repo_name, number, now):
    """The record while a session has the PR's check, else None: a start under way for more than STARTING is over, and
    so is a session whose window is gone."""
    kept = of(state_dir, repo_name, number)
    if kept.get("state") not in ON_IT:
        return None
    if kept["state"] == "starting":
        return None if (clock.since(kept.get("at"), now) or 0) > STARTING.total_seconds() else kept
    return kept if tmux.alive(kept.get("name") or "") else None
