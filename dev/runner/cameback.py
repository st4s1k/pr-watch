"""cameback.py: whether a PR Watch error came back after its fix shipped (the maintainer, 2026-10-12: "I hope they're
new errors, in a sense we are improving, and not fixing the same thing over and over again").

The version an error happened on: the record's own, else the one installed then, read from the installed PR Watch's
actions.log ("pr-watch auto-updated v1.156.0 -> v1.156.2 (app): ..."). An error on the fix's version or a later one came
back; one on an older version, or on a version nothing tells, did not. errorwatch.py --take gives each record its
version and --back checks it, then opens the queued item with the fix that did not hold.
"""
import json
import os
import re

import queuefile

CONFIG = os.path.expanduser("~/Library/Application Support/PR Watch/config.json")   # the installed app's settings
STATE_DIR = "~/Library/Application Support/PR Watch/state"                           # its state_dir when they name none
UPDATED = re.compile(r"(\S+) pr-watch (?:auto-)?updated (v[\d.]+) -> (v[\d.]+)")
OPENS = "Came back after "                                                           # the queued item's first words


def actions_log():
    """The installed PR Watch's actions.log, in the state_dir of its settings."""
    try:
        with open(CONFIG) as f:
            state_dir = json.load(f).get("state_dir") or STATE_DIR
    except (OSError, ValueError, AttributeError):
        state_dir = STATE_DIR
    return os.path.join(os.path.expanduser(state_dir), "actions.log")


def updates():
    """(when, from, to) for each update of PR Watch, oldest first; none when there is no actions.log."""
    try:
        with open(actions_log(), errors="replace") as f:
            return [m.groups() for m in map(UPDATED.match, f) if m]
    except OSError:
        return []


def installed(at, found):
    """The version installed at <at> (UTC, as PR Watch writes its times): the last update's before it, else the one
    the first update after it replaced; None when nothing tells."""
    if not at:
        return None
    before = [new for when, _, new in found if when <= at]
    after = [old for when, old, _ in found if when > at]
    return before[-1] if before else after[0] if after else None


def version_of(record, found):
    """The version a record happened on: its own, else the one installed when it began failing."""
    return record.get("version") or installed(record.get("failingSince") or record.get("firstSeen"), found)


def numbers(version):
    try:
        found = tuple(int(n) for n in (version or "").lstrip("v").split("."))
    except ValueError:
        return None
    return found + (0,) * (3 - len(found))            # v1.156 is v1.156.0


def holds(version, fix):
    """True when <version> has the fix that shipped in <fix>: the same version or a later one."""
    have, need = numbers(version), numbers(fix)
    return have is not None and need is not None and have >= need


def opening(fix_title, fix, commit):
    """The queued item's first line: the fix that did not hold, its version and its commit."""
    return f"{OPENS}{fix_title.strip().rstrip('.')} ({fix}), commit {commit[:7]}: start from why that fix did not hold."


def opened(text, line):
    """The item's text with <line> opening its body, right after its head (the bold title, then its *(size · kind)*,
    else the title alone); as it was when it opens so already."""
    if OPENS in text:
        return text
    head = queuefile.TAG.search(text) or re.search(r"\*\*.+?\*\*", text, re.S)
    at = head.end() if head else 0
    return text[:at] + " " + line + text[at:]
