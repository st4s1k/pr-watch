"""The log: one line per entry in a log of the state folder (actions.log by default)."""
from __future__ import annotations

import os
import re
import sys
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

SETTINGS_LOG = "settings.log"                          # one line per save of config.json that changed something, and
                                                       # per other change of this install: a team preset, an import,
                                                       # the watcher moved here (prwatch.SETTINGS_LINES), a PR's
                                                       # Auto-fix


def one_line(text: Any, limit: Optional[int] = 300) -> str:
    """An error text on one line (gh prints hints on extra lines; a log keeps one line per entry).
    limit None: the whole text."""
    return " ".join(str(text).split())[:limit]


def short_line(text: Any, limit: int) -> str:
    """`text` on one line, cut at a word with "…" when it is longer than `limit` (the "…" counts)."""
    line = one_line(text, None)
    if len(line) <= limit:
        return line
    cut = line[:limit - 1]
    return (cut.rsplit(" ", 1)[0] if " " in cut else cut) + "…"


def log_action(state_dir, line, name="actions.log"):
    """One line in <state_dir>/actions.log (or `name`). Never raises: the folder may be gone (uninstall --purge)."""
    try:
        with open(os.path.join(state_dir, name), "a") as log:
            log.write(f"{clock.now()} {one_line(line, 1000)}\n")
    except OSError:
        pass
PR_LINE = re.compile(r"^(?P<name>[A-Za-z0-9_-]+) PR (?P<number>\d+)\b")


def describe(text: str, source: str = "event") -> Dict[str, Any]:
    """A log line (without its time) in plain short words, for notifications, toasts and the timeline.
    Returns {"short", "kind", "name", "number"}; kind: new, push, reply, resolved, main, released, failed,
    recovered, update, other."""
    found = PR_LINE.match(text)
    name, number = (found.group("name"), int(found.group("number"))) if found else (None, None)
    tag = f"{name} #{number}" if found else ""
    rest = text.split(": ", 1)[1] if ": " in text else text
    rest = rest.split(" · review: ")[0]
    if text.startswith("pr-watch "):
        if "refused" in text or "failed" in text.split(":")[0]:
            return {"short": "Update not installed: " + rest, "kind": "failed", "name": None, "number": None}
        if text.startswith("pr-watch resumed"):
            return {"short": "Pause ended: watching again", "kind": "other", "name": None, "number": None}
        if " updated " in text or text.startswith("pr-watch updated") or "auto-updated" in text:
            short = re.sub(r"^pr-watch (auto-)?updated (\w+) -> (\w+).*", r"Updated \2 → \3", text)
            return {"short": short, "kind": "update", "name": None, "number": None}
        return {"short": text.replace("pr-watch update available", "New version available"), "kind": "update",
                "name": None, "number": None}
    if source == "action":
        body = text.split(": ", 1)[1] if ": " in text else text
        if " still failing since " in text and not found:   # the watcher's reminder, at most every 30 min
            step = text.split(" still failing since ")[0]
            return {"short": step.replace(" ", ": ", 1) + " still failing", "kind": "failed",
                    "name": step.split()[0], "number": None}
        if " recovered (failing since " in text and not found:
            step = text.split(" recovered (failing since ")[0]
            return {"short": step.replace(" ", ": ", 1) + " works again", "kind": "recovered",
                    "name": step.split()[0], "number": None}
        if " failed: " in text and not found:
            step = text.split(" failed: ")[0]
            return {"short": step.replace(" ", ": ", 1) + " failed", "kind": "failed", "name": step.split()[0],
                    "number": None}
        if found and body.startswith("background review "):   # bin/background.py: started, finished, stopped, failed
            what = re.split(r" \(tmux |; ", body[len("background review "):])[0]
            return {"short": f"{tag}: review {what}" + (" in the background" if what == "started" else ""),
                    "kind": "failed" if what.startswith(("failed", "not started", "stopped: over", "may be waiting"))
                    else "other",
                    "name": name, "number": number}
        if body.startswith(("request changes", "comment: ", "dismiss")) or "unblocked from the dashboard" in body:
            what = ("held" if body.startswith("request changes") else "noted in a comment" if body.startswith("comment")
                    else "unblocked by you" if "unblocked" in body else "released")   # a line of the old guard
            return {"short": f"{tag} {what} (old Stale-main guard)", "kind": "other", "name": name, "number": number}
        released = re.search(r"released from .+? \((.+)\)(?:: [\d, ]+)?$", body)   # the old guard's hold, released
        if released:
            why = released.group(1)
            return {"short": f"{tag} released: {why}", "kind": "released", "name": name, "number": number}
        if "failed" in body:
            return {"short": f"{tag}: {body[:80]}", "kind": "failed", "name": name, "number": number}
        return {"short": text, "kind": "other", "name": name, "number": number}
    if not found:
        return {"short": text, "kind": "other", "name": None, "number": None}
    if rest.startswith("new PR by "):
        who = rest[len("new PR by "):].split(":")[0]
        return {"short": f"{tag}: new PR by {who}", "kind": "new", "name": name, "number": number}
    if rest.startswith("pushed"):
        return {"short": f"{tag}: new push", "kind": "push", "name": name, "number": number}
    if rest.startswith("new replies or reviews from "):
        who = rest[len("new replies or reviews from "):]
        return {"short": f"{tag}: reply from {who}", "kind": "reply", "name": name, "number": number}
    if re.search(r" resolved (your comment on |\d+ of your comments$)", rest):
        return {"short": f"{tag}: {rest}", "kind": "resolved", "name": name, "number": number}
    if " moved to " in rest and "after the approval" in rest:   # old lines only: main moving is no event now
        branch = rest.split(" moved to ")[0]
        return {"short": f"{tag}: {branch} moved after your approval", "kind": "main", "name": name, "number": number}
    return {"short": f"{tag}: {rest}", "kind": "other", "name": name, "number": number}
