"""The review sessions' state folder, <state_dir>/background/ (home()), and what its records say of a session: its tmux
name (pr-watch-<repo>-<PR>; a reopened one's ends in REOPENED), a PR's latest pass (past.json), the Claude Code session
in a window (sessions.json, else reopened.json) and the folders reopened sessions work in. Read here; the records are
written by the top for now (bin/background.py: start(), settle(), save_sessions(), reopen())."""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Dict, Optional, Set, TypeVar

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from sessions import api as sessions  # noqa: E402

PREFIX = "pr-watch-"                                   # a review window's tmux name starts with it (until the review names move to bin/sessions/)
REOPENED = "-reopened"                                 # the end of a reopened session's tmux name
TIMER = sessions.TIMER                                 # the review timer's window: a review's name ends in -<pr>
Kept = TypeVar("Kept")


def home(config: Dict[str, Any], *parts: str) -> str:
    """<state_dir>/background/<parts>: the queue, the session records, a folder per session."""
    return os.path.join(config["state_dir"], "background", *parts)


def load(path: str, default: Kept) -> Kept:
    """A JSON file's content when it is of the default's type (a list, a dict), else the default: none, one that does
    not read, or another type."""
    try:
        with open(path) as source:
            data = json.load(source)
        return data if isinstance(data, type(default)) else default
    except (OSError, ValueError):
        return default


def session_name(repo_name: str, number: int) -> str:
    """The tmux name of a PR's review session: pr-watch-<repo>-<PR>."""
    return f"{PREFIX}{repo_name}-{int(number)}"


def reopened_name(repo_name: str, number: int) -> str:
    """The tmux name of a PR's session opened again (Open terminal on a card whose window closed)."""
    return session_name(repo_name, number) + REOPENED


def latest(config: Dict[str, Any], repo_name: Optional[str], number: Any) -> Optional[Dict[str, Any]]:
    """The PR's latest pass's session (past.json), or None."""
    kept = load(home(config, "past.json"), {}).get(f"{repo_name}#{int(number)}") or []
    return kept[-1] if kept and isinstance(kept[-1], dict) else None


def held_copies(config: Dict[str, Any]) -> Set[Any]:
    """The pass folders reopened sessions work in: no sweep or close of their pass removes them."""
    return {record.get("copy") for record in load(home(config, "reopened.json"), {}).values()
            if isinstance(record, dict) and record.get("copy")}


def session_at(config: Dict[str, Any], name: str) -> Optional[str]:
    """The Claude Code session id of the review session in tmux `name` (sessions.json, else reopened.json), or None."""
    for kept in ("sessions.json", "reopened.json"):
        record = load(home(config, kept), {}).get(name)
        if isinstance(record, dict) and record.get("session"):
            return record["session"]
    return None
