"""Where a story's PRs stand, for its row once its session is at step "pr": "PRs open · 2 of 5 merged · #109 waits for
a review"; "3 PRs merged" once none is open. A story has no PR of its own: its subtasks' PRs are the merged ones states.json keeps
(a done story's "delivered" numbers; while it works, each subtask's step entry with its PR) and the open ones the check
found (who.facts()). The wait is the first open PR's, from a reader the caller
gives (the My PRs card's, bin/myprs/ready.py); none given, the row says the counts only.

Why: on 2026-10-20 a story's row said "Building · opening the PR" while #107 and #108 were merged and #109 to #111
waited for a review."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import states  # noqa: E402

OPEN = "PRs open"


def counts(state_dir: str, story: str, subtasks: list, found: dict) -> tuple:
    """(open, merged) PRs of the story: the open ones the check found (who.facts()), the merged ones states.json keeps."""
    steps = states.steps(state_dir)
    delivered = (steps.get(story) or {}).get("delivered")
    merged = len(delivered["merged"]) if delivered else sum(1 for key in subtasks if (steps.get(key) or {}).get("pr"))
    return sum(1 for key in subtasks if (found.get(key) or {}).get("pr")), merged


def line(state_dir: str, story: str, subtasks: list, found: dict,
         wait: Callable[[dict], str | None] = lambda pr: None) -> dict | None:
    """{"kind": "pr", "text"} of the story's PRs, or None when it has none yet (the row says it opens one).
    subtasks: the story's tickets; found: who.facts(); wait(pr): the words of what the open PR waits for, or None."""
    count, merged = counts(state_dir, story, subtasks, found)
    if not merged and not count:
        return None
    if not count:
        return {"kind": "pr", "text": f"{merged} {'PR' if merged == 1 else 'PRs'} merged"}
    opened = [pr for pr in ((found.get(key) or {}).get("pr") for key in subtasks) if pr]
    total = f"{merged} of {merged + count} merged"
    waits = wait(opened[0])
    return {"kind": "pr", "text": " · ".join(part for part in (OPEN, total, waits) if part)}
