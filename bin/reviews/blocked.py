"""A pass whose first message a hook blocked, at the sessions' turn (turn.settle_one()). Seen 2026-11-03 on ops#179: a
hook in the maintainer's settings (SonarQube's secret scan, "not authenticated") blocked each review's first message;
the session sat idle with its prompt in the input box, the app showed the pass as running. Claude Code writes the block
to the session's transcript as a `system` line, subtype `informational`, whose content starts "UserPromptSubmit
operation blocked by hook". A pass whose transcript has that line and no assistant turn is blocked: its process ended,
its window closed, its claim and lock off as a stop ends it, one line in Errors with the hook's words, and the pass in
line again once; a second block of the same PR stays stopped. The report is one per PR: its words are the same for
every session of the PR, so the Errors panel counts up instead of adding a line."""
from __future__ import annotations

import json
import sys
from datetime import datetime
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import one_line  # noqa: E402
from health import api as health  # noqa: E402
from reviews import frozen, passend, queue  # noqa: E402
from reviews.top import Said, Top  # noqa: E402

BLOCK = "UserPromptSubmit operation blocked by hook"   # how the content of the transcript's line starts
LOCK_WHY = "stopped because a hook blocked its first message; the review starts again"
MESSAGE = "A hook blocked the first message of the review of {short}: {words}"
HINT = ("Nothing to do if the hook works again: the review starts again by itself. Otherwise fix the hook named in "
        "the message (the user's Claude Code settings); Review now on its card starts a new pass.")


def blocked_words(path: Optional[str]) -> Optional[str]:
    """The hook's words when the transcript at `path` has a blocked-by-hook line and no assistant turn, else None."""
    words = None
    try:
        with open(path or "", errors="replace") as lines:
            for line in lines:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                if not isinstance(entry, dict):
                    continue
                if entry.get("type") == "assistant":
                    return None
                content = entry.get("content")
                if entry.get("type") == "system" and entry.get("subtype") == "informational" \
                        and isinstance(content, str) and content.startswith(BLOCK):
                    words = words or content
    except OSError:
        return None
    return words


def turn(top: Top, config: Dict[str, Any], sessions: Dict[str, Any], name: str, record: Dict[str, Any],
         now: datetime, report: Callable[..., None]) -> Optional[List[Said]]:
    """None while the pass is not blocked; else the pass stopped, reported (report: turn.failed()) and, once, queued
    again: what to log."""
    words = blocked_words(health.transcript(record.get("session") or ""))
    if words is None:
        return None
    frozen.end_process(name)
    note, running = top.stop_over(config, sessions, name, record, now, LOCK_WHY, "blocked", "a hook blocked it")
    repo = passend.repo_of(config, record)
    again = repo is not None and not record.get("retried")
    if again and repo is not None:
        top.try_again(config, repo, record, retried=True)
    then = "started again" if again else "stopped there twice, not started again"
    short = f"{record['repo']} #{record['pr']}"
    message = MESSAGE.format(short=short, words=one_line(words, 300))
    report(top, config, record, "warning", message, f"tmux {name}{note}\nIt is {then}.\n{words}", HINT)
    tag = f"{record['repo']} PR {record['pr']}"
    return [(f"{tag}: {queue.noun(record)} blocked by a hook: {then} (tmux {name}){note}", message)] \
        + ([] if again else queue.drop_hidden(top, config, running, record.get("repo"), record.get("pr")))
