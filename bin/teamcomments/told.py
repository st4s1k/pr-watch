"""What pr-watch told your session of teammates' comments (with the PR's Auto-fix on: bin/teamcarry.py), so each one
is told once, <state_dir>/team-comments/told.json:

    {"<repo name>#<number>": {"ids": [the comments told, by GitHub's id]}}

What is told: a comment not yours in a thread still open, not answered by you and not marked on the card. Taking them
marks them told, under the file's lock: two turns at once never tell one twice. The check drops the PRs no longer
read."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from teamcomments import marks, read  # noqa: E402


def path(state_dir):
    return os.path.join(state_dir, read.FOLDER, "told.json")


def untold(record, marked, ids):
    """[comment] to tell of one PR's record: in each thread open, not answered and not marked, the comments not yours
    and not told yet, each with its thread's place ("path", "line", "outdated") and "opens" (it opened the thread)."""
    found = []
    for thread in (record or {}).get("threads") or []:
        if thread.get("answered") or marked.get(thread["id"]):
            continue
        for at, comment in enumerate(thread.get("comments") or []):
            if not comment.get("mine") and comment.get("id") not in ids:
                found.append(dict(comment, path=thread.get("path"), line=thread.get("line"),
                                  outdated=thread.get("outdated"), opens=at == 0))
    return found


def take(state_dir, repo_name, number, ready=lambda: True):
    """The comments of the PR to tell now (untold()), marked told; none while ready() says nobody can take them (they
    wait)."""
    key, where = f"{repo_name}#{int(number)}", path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        ids = set((data.get(key) or {}).get("ids") or [])
        fresh = untold(read.read(state_dir).get(key), marks.of(state_dir).get(key) or {}, ids)
        if not fresh or not ready():
            return []
        data[key] = {"ids": sorted(ids | {comment["id"] for comment in fresh}, key=str)}
        files.write_json(where, data)
    return fresh


def prune(state_dir, found):
    """The PRs the read no longer has go. found: read.read()."""
    gone = [key for key in files.read_tables(path(state_dir)) if key not in found]
    files.drop_keys(path(state_dir), gone)
