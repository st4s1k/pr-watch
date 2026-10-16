"""The permission mode each session PR Watch started runs in, kept at its launch (bin/devhands.py): auto for its
session on a ticket, don't-ask for its own fixer. The messenger (core/messenger.py) runs in it, as Claude Code holds a
message for an approval only between sessions in different modes: PR Watch's Build it, your answer and the findings
reach its own session without a click in its window. A session you opened has none kept: the messenger stays in
don't-ask, and Claude Code may still hold a message to it. One file per session, <state_dir>/sessionmodes/<id>; it goes
when the session ends (devhands.drop_grants()). The maintainer, 2026-10-13: "consistency and congruency is key, take
from ticket workflow the inspiration and make it automated".
"""
from __future__ import annotations

import os
import sys
from typing import Optional, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "sessionmodes"
FLAG = "--permission-mode"
# the modes a messenger may run in: never one that skips Claude Code's checks (bypassPermissions)
MODES = ("auto", "dontAsk", "acceptEdits", "default")


def path_of(state_dir: str, session: Optional[str]) -> Optional[str]:
    """Its file, or None for a session id that is no plain name (none, or one with a path in it)."""
    if not session or os.path.basename(session) != session or session.startswith("."):
        return None
    return os.path.join(state_dir, FOLDER, session)


def mode_in(flags: Sequence[str]) -> Optional[str]:
    """The mode Claude Code's `flags` start a session in, when it is one of MODES."""
    flags = list(flags)
    at = flags.index(FLAG) + 1 if FLAG in flags else len(flags)
    return flags[at] if at < len(flags) and flags[at] in MODES else None


def keep(state_dir: str, session: Optional[str], flags: Sequence[str]) -> None:
    """The mode of the session PR Watch just launched with `flags`; nothing for one it does not know."""
    path, mode = path_of(state_dir, session), mode_in(flags)
    if path and mode:
        files.write_text(path, mode)


def of(state_dir: str, session: Optional[str]) -> Optional[str]:
    """The mode PR Watch started the session in, or None: a session of yours, or one whose file is gone or unknown."""
    path = path_of(state_dir, session)
    try:
        with open(path or "") as source:
            mode = source.read().strip()
    except OSError:
        return None
    return mode if mode in MODES else None


def drop(state_dir: str, session: Optional[str]) -> None:
    """Its mode goes: the session ended."""
    path = path_of(state_dir, session)
    if path:
        try:
            os.remove(path)
        except OSError:
            pass
