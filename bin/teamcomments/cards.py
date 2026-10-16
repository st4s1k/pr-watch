"""What a My PRs card shows of its teammates' comments: the check's read (read.py) with your marks (marks.py) and
your session's word on each (said.py).

    {"threads": [a thread as read, with "label": its short name (c812, the key of its owner line: bin/owners.py),
                 "mark": yours or None, "said": your session's word while it holds (none once the teammate
                 commented after it: settled.current()), without the diff its fix was sent with (the review's), or
                 None, "replied": a reply of yours is its last on GitHub (its draft and Post go), "noted": an approving
                 review's note your session said not changed, no reply of yours to it (settled.noted()), "unread":
                 the login Merge waits for to read your "not changed" reply, or None (readback.py)],
                 "changesRequested": [logins]}, or None when GitHub has
    no thread of a teammate's and no change request

No GitHub call. A thread resolved on GitHub ("resolved"), answered by you ("answered", also once its drafted reply is
posted from the card, or "noted"), or marked shows muted and is not counted; the page counts the rest with the private
review's open findings."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import marks, read, readback, said, settled  # noqa: E402


def card(state_dir, repo_name, number, found=None, marked=None, words=None):
    """One PR's part of its card. found, marked, words: read.read(), marks.of() and said.of() when the caller has
    them already."""
    key = f"{repo_name}#{int(number)}"
    record = (read.read(state_dir) if found is None else found).get(key) or {}
    mine = ((marks.of(state_dir) if marked is None else marked).get(key)) or {}
    pr_words = ((said.of(state_dir) if words is None else words).get(key)) or {}
    threads = []
    for thread in record.get("threads") or []:
        word = settled.current(thread, pr_words.get(thread["id"]) or {})
        shown = {name: value for name, value in word.items() if name != "diff"}
        threads.append(dict(thread, label=read.label(thread), mark=mine.get(thread["id"]), said=shown or None,
                            replied=bool(thread.get("answered")), answered=not settled.is_open(thread, None, word),
                            noted=settled.noted(thread, word), unread=readback.unread(thread, word, record)))
    if not threads and not record.get("changesRequested"):
        return None
    return {"threads": threads, "changesRequested": list(record.get("changesRequested") or [])}
