"""A story's session sees its PRs' state (the ticket folder's prs-status.txt, written by bin/storystatus.py) with every
message it gets, added by code, so it never answers from an old picture and is never asked to check. messages.send()
adds it; a prompt typed there gets it from a UserPromptSubmit hook (bin/storyfooter.py prints block()). A session of no
story, or a story with no file, gets nothing added.

Why: the maintainer, 2026-10-19, after typing "check the review sessions again" into a story's session to learn its
PRs' state: "I want the impl session to get notified if something meaningful, important to it changes in My PRs"."""
from __future__ import annotations

import os
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import api as tickets  # noqa: E402

HEAD = "Your story's PRs now:"
FILE = "prs-status.txt"                                # in the ticket's folder; storystatus.FILE writes it


def block(path: str) -> str:
    """The heading and the lines of the file `path` as they are now, "" when it has none."""
    try:
        with open(path, encoding="utf-8") as source:
            shown = source.read().strip()
    except OSError:
        return ""
    return f"{HEAD}\n{shown}" if shown else ""


def file_of(state_dir: str, session: Optional[str]) -> str:
    """The status file of the story whose session is `session`, "" for a session of no story."""
    for record in tickets.started(state_dir).values():
        if session and record.get("session") == session:
            return os.path.join(tickets.folder(state_dir, record["key"]), FILE)
    return ""


def added(state_dir: str, session: Optional[str], text: str) -> str:
    """`text` with the session's story's PRs' state under it, as it is now."""
    shown = block(file_of(state_dir, session)) if session else ""
    return f"{text}\n\n{shown}" if shown else text
