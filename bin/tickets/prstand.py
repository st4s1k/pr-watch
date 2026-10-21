"""Where a story's PRs stand, for its row once its session is at step "pr": "PRs open · 2 of 5 merged · #109 waits for
a review". A story has no PR of its own: its subtasks' PRs are the merged ones finish.py saw (their entries name the
story) and the open ones the check found (who.facts()). The wait is the first open PR's, from a reader the caller
gives (the My PRs card's, bin/myprs/ready.py); none given, the row says the counts only.

Why: on 2026-10-20 API-4664's row said "Building · opening the PR" while #107 and #108 were merged and #109 to #111
waited for a review."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import finish  # noqa: E402

OPEN, MERGED = "PRs open", "PRs merged"


def line(state_dir: str, story: str, subtasks: list, found: dict,
         wait: Callable[[dict], str | None] = lambda pr: None) -> dict | None:
    """{"kind": "pr", "text"} of the story's PRs, or None when it has none yet (the row says it opens one).
    subtasks: the story's tickets; found: who.facts(); wait(pr): the words of what the open PR waits for, or None."""
    kept = finish.kept(state_dir)
    merged = sum(1 for key in subtasks if (kept.get(key) or {}).get("story") == story and kept[key].get("merged"))
    opened = [pr for pr in ((found.get(key) or {}).get("pr") for key in subtasks) if pr]
    if not merged and not opened:
        return None
    total = f"{merged} of {merged + len(opened)} merged"
    if not opened:
        return {"kind": "pr", "text": f"{MERGED} · {total}"}
    waits = wait(opened[0])
    return {"kind": "pr", "text": " · ".join(part for part in (OPEN, total, waits) if part)}
