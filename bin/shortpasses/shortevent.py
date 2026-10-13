"""A short pass decided as an event (shortpass.py): the look of its kind found something new on a PR, and a pass goes
in line by the rules every event follows. Its kind's setting (SETTING) off for the PR, or a Not reviewed PR of
someone else: none; background sessions off: none; else automatic review's decision (the top's): its repo's Auto
review, the working hours (outside them it waits for their start), the size and the daily limit (counted when it
goes in line now)."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings import api as settings  # noqa: E402
from shortpasses.top import Top  # noqa: E402

# puts a pass in line: queue(repo, number, lines, why, data, private)
Queue = Callable[[Dict[str, Any], int, Optional[int], Optional[str], Any, bool], None]


def wanted(config: Dict[str, Any], repo: Dict[str, Any], author: Optional[str], mine: bool, setting: str) -> bool:
    """True when a short pass of `setting` may run for a PR by `author`: on for it, and (not your own) not Not
    reviewed."""
    found = settings.pr_settings(config, repo, author)
    return bool(found[setting] and (mine or found["review_level"] != "none"))


def decide(top: Top, config: Dict[str, Any], repo: Dict[str, Any], pr: Dict[str, Any], setting: str, noun: str,
           background_on: bool, queue: Optional[Queue], data: Any) -> str:
    """The decision on one PR's short pass, in the words of its event line ("conflict pass", "no conflict pass (off)",
    "conflict pass notify only (outside …)"). pr: {number, lines (what the size limit reads), author, mine}. A pass
    due now, or at the hours' start, goes in line: queue(repo, number, lines, why, data, private)."""
    mine = bool(pr.get("mine"))
    if not wanted(config, repo, pr.get("author"), mine, setting):
        return f"no {noun} (off)"
    if not background_on:
        return f"no {noun} (automatic review off)"
    auto, decision = top.review_decision(config, repo, pr.get("lines"), pr.get("author"))
    why = "auto" if auto else "hours" if top.waits_for_hours(decision) else None
    if auto:
        top.count_auto(config)
    if why and queue:
        queue(repo, int(pr["number"]), pr.get("lines"), why, data, mine)
    return noun + ("" if auto else f" {decision}")
