"""A short pass decided as an event (bin/shortpass.py): the look of its kind found something new on a PR, and a pass
goes in line by the rules every event follows. Its setting (suggest_conflicts, investigate_checks) off for the PR,
or a Not reviewed PR of someone else: none; background sessions off: none; else automatic review's decision: its
repo's Auto review, the working hours (outside them it waits for their start), the size and the daily limit (counted
when it goes in line now)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402


def wanted(config, repo, author, mine, setting):
    """True when a short pass of `setting` may run for a PR by `author`: on for it, and (not your own) not Not
    reviewed."""
    settings = prwatch.pr_settings(config, repo, author)
    return settings[setting] and (mine or settings["review_level"] != "none")


def decide(config, repo, pr, setting, noun, background_on, queue, data):
    """The decision on one PR's short pass, in the words of its event line ("conflict pass", "no conflict pass (off)",
    "conflict pass notify only (outside …)"). pr: {number, lines (what the size limit reads), author, mine}. A pass
    due now, or at the hours' start, goes in line: queue(repo, number, lines, why, data, private)."""
    mine = bool(pr.get("mine"))
    if not wanted(config, repo, pr.get("author"), mine, setting):
        return f"no {noun} (off)"
    if not background_on:
        return f"no {noun} (automatic review off)"
    auto, decision = prwatch.review_decision(config, repo, pr.get("lines"), author=pr.get("author"))
    why = "auto" if auto else "hours" if decision.startswith(prwatch.OUTSIDE) else None
    if auto:
        prwatch.count_auto(config)
    if why and queue:
        queue(repo, int(pr["number"]), pr.get("lines"), why, data, mine)
    return noun + ("" if auto else f" {decision}")
