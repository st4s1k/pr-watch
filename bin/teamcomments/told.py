"""What pr-watch told your session of teammates' comments (with the PR's Auto-fix on: bin/teamcarry.py), so each one
is told once, <state_dir>/team-comments/told.json:

    {"<repo name>#<number>": {"ids": [the comments told, by GitHub's id], "words": WORDS}}

What is told: a comment not yours in a thread GitHub has open (not resolved), not answered by you and not marked on
the card. Taking them
marks them told, under the file's lock: two turns at once never tell one twice. A PR told in older words (no
"words", or another) is told its open comments once more: before WORDS your session never heard the command that says
what it did with each, and Auto-push waits for that word. The check drops the PRs no longer read."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from teamcomments import marks, read, settled  # noqa: E402

WORDS = 2                                              # the words told now: each comment's label and the command


def path(state_dir):
    return os.path.join(state_dir, read.FOLDER, "told.json")


def untold(record, marked, ids):
    """[comment] to tell of one PR's record: in each thread not resolved, answered or marked, the comments not yours
    and not told yet, each with its thread's place ("path", "line", "outdated", "kind": a comment on no line), its
    "label" (read.label(): your session's word names it) and "opens" (it opened the thread)."""
    found = []
    for thread in (record or {}).get("threads") or []:
        if not read.unresolved(thread) or thread.get("answered") or marked.get(thread["id"]):
            continue
        for at, comment in enumerate(thread.get("comments") or []):
            if not comment.get("mine") and comment.get("id") not in ids:
                found.append(dict(comment, path=thread.get("path"), line=thread.get("line"), kind=thread.get("kind"),
                                  outdated=thread.get("outdated"), label=read.label(thread), opens=at == 0))
    return found


def told_ids(entry):
    """The comments a PR's entry says were told; none when told in older words (they are told again)."""
    return set(entry.get("ids") or []) if entry.get("words") == WORDS else set()


def pending(state_dir, repo_name, number):
    """The labels of the PR's threads with a comment take() would tell now, nothing marked told: a teammate's new
    comment that waits for a session (bin/takeover.py starts one for it)."""
    key = f"{repo_name}#{int(number)}"
    ids = told_ids(files.read_tables(path(state_dir)).get(key) or {})
    fresh = untold(read.read(state_dir).get(key), marks.of(state_dir).get(key) or {}, ids)
    return sorted({one["label"] for one in fresh})


def take(state_dir, repo_name, number, ready=lambda: True):
    """The comments of the PR to tell now (untold()), marked told; none while ready() says nobody can take them (they
    wait)."""
    key, where = f"{repo_name}#{int(number)}", path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        ids = told_ids(data.get(key) or {})
        fresh = untold(read.read(state_dir).get(key), marks.of(state_dir).get(key) or {}, ids)
        if not fresh or not ready():
            return []
        data[key] = {"ids": sorted(ids | {comment["id"] for comment in fresh}, key=str), "words": WORDS}
        files.write_json(where, data)
    return fresh


def waiting(state_dir, repo_name, number):
    """{label: when the newest comment told of it came} of the PR's threads with a comment told to your session that
    still wait for its word (settled.WAITING): what its ack takes and the card names an owner under (bin/answers.py,
    bin/owners.py)."""
    ids = set((files.read_tables(path(state_dir)).get(f"{repo_name}#{int(number)}") or {}).get("ids") or [])
    if not ids:                                           # nothing told of the PR: no other file read
        return {}
    found = {}
    for thread, mark, word in settled.threads(state_dir, repo_name, number):
        told = [one.get("at") or "" for one in thread.get("comments") or [] if one.get("id") in ids]
        if told and settled.waits(thread, mark, word) == settled.WAITING:
            found[read.label(thread)] = max(told)
    return found


def retell(state_dir, repo_name, number, labels):
    """The comments of these threads (labels) are told again, to the session that has the PR now: one that took it
    from yours never heard them (bin/takeover.py)."""
    key, where, labels = f"{repo_name}#{int(number)}", path(state_dir), set(labels)
    threads = [one for one in (read.read(state_dir).get(key) or {}).get("threads") or [] if read.label(one) in labels]
    drop = {comment.get("id") for one in threads for comment in one.get("comments") or []}
    if not drop:                                          # nothing told of them: no file touched
        return
    with files.locked(where):
        data = files.read_tables(where)
        entry = data.get(key) or {}
        if drop & set(entry.get("ids") or []):
            data[key] = dict(entry, ids=[one for one in entry["ids"] if one not in drop])
            files.write_json(where, data)


def prune(state_dir, found):
    """The PRs the read no longer has go. found: read.read()."""
    gone = [key for key in files.read_tables(path(state_dir)) if key not in found]
    files.drop_keys(path(state_dir), gone)
