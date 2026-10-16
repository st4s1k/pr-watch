"""What Merge did to each PR of yours, <state_dir>/automerge/tries.json, so a restart keeps it:

    {"<repo name>#<number>": {"head": the head it tried,
                              "tries": how many merges GitHub refused at that head,
                              "refused": what GitHub answered the last time,
                              "merged": when it merged it, "method": how,
                              "at": when it last tried}}

A new head starts again: its own tries. Written by the watcher's check, one writer at a time; a PR no longer open
goes at the next check that read its repo."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "automerge"


def path(state_dir):
    return os.path.join(state_dir, FOLDER, "tries.json")


def of(state_dir):
    """{"<repo>#<number>": its record}."""
    return files.read_tables(path(state_dir))


def at_head(records, key, head):
    """The record of `key` when it is of this head, else {}: a push starts again."""
    found = records.get(key) or {}
    return found if found.get("head") == head else {}


def put(state_dir, key, record):
    files.put_key(path(state_dir), key, record)       # its lock makes the folder


def forget(state_dir, repo_name, open_numbers):
    """The records of that repo's PRs no longer open go."""
    forget_in(path(state_dir), repo_name, open_numbers)


def forget_in(table_path, repo_name, open_numbers):
    """In a file of {"<repo>#<number>": ...} (this one, approval.py's), that repo's PRs no longer open go."""
    gone = [key for key in files.read_tables(table_path) if key.rsplit("#", 1)[0] == repo_name
            and int(key.rsplit("#", 1)[1]) not in open_numbers]
    files.drop_keys(table_path, gone)
