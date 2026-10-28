"""The teammates' comments of other PRs a staged change was sent under (bin/threadreply.py): one item each, kept with the
push, for the Push step's panel to list (dashboard/ui/itemwords/)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from fixpush import words  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402


def of(state_dir, ids, text):
    """One item per id of `ids` ("c15502"), found in the comments read of any PR: {"id", "pr" (its number, None when
    no PR has it), "by", "name", "words" (the first line of its first comment), "text" (the whole comment), "fix" (the
    session's reply `text`, its first line)}."""
    read = teamcomments.found(state_dir)
    return [{**_comment(read, one), "id": one, "fix": words.few(text)} for one in ids]


def _comment(read, one):
    for key, record in read.items():
        thread = teamcomments.named(record, one)
        if thread:
            first = (thread.get("comments") or [{}])[0]
            said = str(first.get("text") or "")
            return {"pr": int(key.rsplit("#", 1)[1]), "by": thread.get("by") or "", "name": thread.get("name") or "",
                    "words": (said.strip().splitlines() or [""])[0].strip(), "text": said}
    return {"pr": None, "by": "", "name": "", "words": "", "text": ""}
