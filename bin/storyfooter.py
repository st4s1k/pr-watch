#!/usr/bin/python3
"""A story's session sees its PRs' state (bin/storystatus.py's prs-status.txt) with every message it gets, added by
code, so it never answers from an old picture and is never asked to check. A message PR Watch sends it
(bin/reviews/messages.py send()) carries the lines under it; a prompt the maintainer types there gets them from a
UserPromptSubmit hook in its launch settings (devhands.with_status()): `storyfooter.py <file>` prints them as the
hook's added context. No extra turn. A session of no story, or a story with no file, gets nothing added.

Why: the maintainer, 2026-10-19, after typing "check the review sessions again" into a story's session to learn its
PRs' state: "I want the impl session to get notified if something meaningful, important to it changes in My PRs".
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

HEAD = "Your story's PRs now:"


def block(path):
    """The heading and the lines of the file `path` as they are now, "" when it has none."""
    try:
        with open(path, encoding="utf-8") as source:
            shown = source.read().strip()
    except OSError:
        return ""
    return f"{HEAD}\n{shown}" if shown else ""


def file_of(state_dir, session):
    """The status file of the story whose session is `session`, "" for a session of no story."""
    import storystatus
    from tickets import api as tickets
    for record in tickets.started(state_dir).values():
        if session and record.get("session") == session:
            return os.path.join(tickets.folder(state_dir, record["key"]), storystatus.FILE)
    return ""


def added(state_dir, session, text):
    """`text` with the session's story's PRs' state under it, as it is now."""
    shown = block(file_of(state_dir, session)) if session else ""
    return f"{text}\n\n{shown}" if shown else text


if __name__ == "__main__":
    print(block(sys.argv[1]) if len(sys.argv) > 1 else "")
