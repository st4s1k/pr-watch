"""Your marks on teammates' comments, from the status menu of each on its My PRs card, <state_dir>/team-comments/
marks.json: here only, nothing changes on GitHub.

    {"<repo name>#<number>": {"<thread id>": "done" | "not relevant" | "left as is"}}

Written by the dashboard, one writer at a time; the check drops the marks of threads and PRs no longer read (a thread
resolved on GitHub, a PR merged or closed)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from teamcomments import read  # noqa: E402

MARKS = ("done", "not relevant", "left as is")         # the status menu's words; "" opens the comment again


def path(state_dir):
    return os.path.join(state_dir, read.FOLDER, "marks.json")


def of(state_dir):
    """{"<repo>#<number>": {thread id: its mark}}."""
    return files.read_tables(path(state_dir))


def mark(state_dir, key, thread_id, value):
    """One thread's mark set ("" or None: it goes), under the file's lock."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        marks = {one: kept for one, kept in (data.get(key) or {}).items() if one != thread_id}
        if value:
            marks[thread_id] = value
        data[key] = marks
        files.write_json(where, {one: kept for one, kept in data.items() if kept})


def prune(state_dir, found):
    """The marks of threads (and PRs) the read no longer has go. found: read.read()."""
    where = path(state_dir)
    if not os.path.exists(where):
        return
    with files.locked(where):
        data = files.read_tables(where)
        kept = {key: {one: value for one, value in marks.items()
                      if one in {thread["id"] for thread in (found.get(key) or {}).get("threads") or []}}
                for key, marks in data.items()}
        kept = {key: marks for key, marks in kept.items() if marks}
        if kept != data:
            files.write_json(where, kept)
