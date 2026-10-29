"""The review sessions' state folder, <state_dir>/background/ (home()), and what its records say of a session: its tmux
name (review-<repo>-<PR>, from the name table; a reopened one's ends in -2), a PR's latest pass (past.json), the Claude Code session
in a window (sessions.json, else reopened.json) and the folders reopened sessions work in. Read here; the records are
written by the top for now (bin/background.py: start(), settle(), save_sessions(), reopen()). Also removes the
folders of a PR that is gone (forget_folders())."""
from __future__ import annotations

import json
import os
import re
import shutil
import sys
from typing import Any, Dict, Optional, Set, TypeVar

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from sessions import api as sessions  # noqa: E402

TIMER = sessions.TIMER                                 # the review timer's window: a review's name ends in -<pr>
Kept = TypeVar("Kept")
SESSIONS, QUEUE, FAILING = "sessions.json", "queue.json", "failing.json"   # in home(): the passes, the line, the starts that fail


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
    """The tmux name of a PR's review session: review-<repo>-<PR>."""
    return sessions.make("review", repo_name, int(number))


def reopened_name(repo_name: str, number: int) -> str:
    """The tmux name of a PR's session opened again (Open terminal on a card whose window closed): round 2."""
    return sessions.make("review", repo_name, int(number), round=2)


def name_in(found: Dict[str, Any], repo_name: str, number: int, reopened: bool = False) -> str:
    """The window's name to look for in a record file (`found`, loaded): the new one, or the old
    `pr-watch-<repo>-<PR>[-reopened]` when the file has only that one (a window that started before the new names)."""
    new = reopened_name(repo_name, number) if reopened else session_name(repo_name, number)
    old = f"pr-watch-{repo_name}-{int(number)}" + ("-reopened" if reopened else "")
    return old if new not in found and old in found else new


def forget_folders(state_dir: str, repo_name: str, kept: Set[int]) -> None:
    """Removes the review folders (background/review-<repo>-<PR>, older pr-watch-<repo>-<PR>, each with -2 or
    -reopened) of the repo's PRs not in `kept`, but those a window is still open for (sessions.json, reopened.json)."""
    background = os.path.join(state_dir, "background")
    ours = re.compile(rf"(?:review|pr-watch)-{re.escape(repo_name)}-(\d+)(?:-2|-reopened)?")
    open_now = set(load(os.path.join(background, "sessions.json"), {})) | set(
        load(os.path.join(background, "reopened.json"), {}))
    for name in os.listdir(background) if os.path.isdir(background) else []:
        found = ours.fullmatch(name)
        if found and int(found.group(1)) not in kept and name not in open_now:
            shutil.rmtree(os.path.join(background, name), ignore_errors=True)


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
