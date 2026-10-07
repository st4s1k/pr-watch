"""What a My PRs card shows of its teammates' comments: the check's read (read.py) with your marks (marks.py).

    {"threads": [a thread as read, with "mark": yours or None], "changesRequested": [logins]}, or None when nothing
    is open on GitHub

No GitHub call. A thread answered by you ("answered") or marked shows muted and is not counted; the page counts the
rest with the private review's open findings."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import marks, read  # noqa: E402


def card(state_dir, repo_name, number, found=None, marked=None):
    """One PR's part of its card. found, marked: read.read() and marks.of() when the caller has them already."""
    key = f"{repo_name}#{int(number)}"
    record = (read.read(state_dir) if found is None else found).get(key) or {}
    mine = ((marks.of(state_dir) if marked is None else marked).get(key)) or {}
    threads = [dict(thread, mark=mine.get(thread["id"])) for thread in record.get("threads") or []]
    if not threads and not record.get("changesRequested"):
        return None
    return {"threads": threads, "changesRequested": list(record.get("changesRequested") or [])}
