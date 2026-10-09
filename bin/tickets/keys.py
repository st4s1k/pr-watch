"""A Jira key as the tickets plugin takes it from a command: a project's letters, a dash and a number (ABC-123). It
names a folder and a record, so nothing else passes."""
from __future__ import annotations

import re

KEY = re.compile(r"[A-Z][A-Z0-9_]*-[1-9][0-9]*")


def checked(key: str) -> str:
    """The key; ValueError for one that is no Jira key (it would name another folder or record)."""
    if not KEY.fullmatch(key or ""):
        raise ValueError(f"{key!r} is no Jira key: a project's letters, a dash and a number, as ABC-123")
    return key
