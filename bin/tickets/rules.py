"""Your rules for a ticket in a private review of its PR: a PR that PR Watch's session on a ticket made gets one start
line (bin/selfstart.py) naming the instructions-shared.md that session's start wrote in the ticket's folder
(extraprompt.py). The review reads it, and the skills it names, before any finding, and never raises what they rule out.
The session that made it: the one on the PR's key, or on its story building its subtasks (starts.holding()), started
in the PR's repo; no such session, or no instructions for that repo (no file), no line.

Why: the maintainer, 2026-10-16: a private review raised the PR's title, which follows their ticket's rule
("[<subtask key>] <Jira title>"); it agreed once the ticket's session answered with the rule, one round lost."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import extraprompt, read, starts, work  # noqa: E402

LINE = ("ticket's rules: {path} (read only): your user's rules for this ticket; read it, and the skills it names, "
        "before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)")


def path_of(state_dir: str, key: str, repo: str) -> str | None:
    """The instructions-shared.md of PR Watch's session that worked on ticket `key` in `repo`, or None: no such
    session, or none written (no instructions for that repo, or only texts for the story's session alone)."""
    _, record = starts.holding(state_dir, key, read.story_of(state_dir, key))
    if not record or record.get("repo") != repo:
        return None
    try:
        where = os.path.join(work.folder(state_dir, record.get("key") or ""), extraprompt.SHARED)
    except ValueError:                                    # a record with no Jira key: no folder of its own
        return None
    return where if os.path.isfile(where) else None


def start_lines(state_dir: str, key: str | None, repo: str) -> list:
    """The private review's start line naming that file (LINE), [] with none or no ticket."""
    where = path_of(state_dir, key, repo) if key else None
    return [LINE.format(path=where)] if where else []
