"""The check's round: when the watcher's last check started (<state_dir>/.pr-watchd.last, written by bin/pr-watchd.py
at each start), and whether something kept at a time is due again. The check's interval is the only timer for remote
state (DECISIONS.md, "The check's interval is the only timer for remote state."): a failed read or retry of GitHub
or Jira goes again at the next check, never on a timer of its own."""
from __future__ import annotations

import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402

LAST = ".pr-watchd.last"                               # when the last check started: a stamp (clock.STAMP)


def begin(state_dir, at):
    """A check starts at `at` (a stamp), written whole: the dashboard and the next start read it."""
    files.write_text(os.path.join(state_dir, LAST), at + "\n")


def started(state_dir) -> datetime | None:
    """When the last check started; None before the first, or for a mark that cannot be read."""
    try:
        with open(os.path.join(state_dir, LAST)) as mark:
            return clock.parse_stamp(mark.read().strip())
    except (OSError, ValueError):
        return None


def due(state_dir, at):
    """True when something kept at `at` (a stamp) is due again: a check started after it. False before any check, or
    while the check that kept it runs; True when `at` cannot be read (never stuck on a broken record)."""
    last = started(state_dir)
    if last is None:
        return False
    try:
        return clock.parse_stamp(at) < last
    except (TypeError, ValueError):
        return True
