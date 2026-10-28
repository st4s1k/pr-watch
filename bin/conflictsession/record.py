"""Each conflict session's record, <state_dir>/conflictsessions.json.

    {"<repo>#<PR>": {"key": "<main7>@<PR head>", "state": "starting" | "waits" | "started" | "solved" | "call",
                     "name", "session", "where", "at", "why"}}

key: the conflict it is for (main's first 7 and the PR's head), at: the stamp of the state, why: the card's words for
"waits", "solved" and "call"."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from thread.api import key_of  # noqa: E402

FILE = "conflictsessions.json"                         # in the state folder
ON_IT = ("starting", "started")                        # the states in which a session has the conflict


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
