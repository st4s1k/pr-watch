"""The switches the dashboard, the menu-bar panel and pr-watch-ctl.sh flip in config.json (prwatch.py set-auto-review,
set-auto-rebase, set-auto-fix, set-auto-push, set-auto-merge, set-mine-review): Automatic review, everywhere or for
one repo, and Auto-rebase, Auto-fix, Auto-push, Merge (bin/automerge/) and My PRs' Auto review (bin/minereview.py),
everywhere only; My tickets' Plan, Build and Fully automatic (set-ticket-plan, …: bin/tickets/flow.py), off by default. A repo's
switch is on unless turned off there: on is not written."""
from __future__ import annotations

from typing import Any, Dict, Optional


def repo_review(entry: Dict[str, Any], on: bool) -> None:
    if on:
        entry.pop("auto_review", None)
    else:
        entry["auto_review"] = False


# action: (config key everywhere, the switch's name, a repo's setter (None: none per repo), what on adds)
SWITCHES = {"set-auto-review": ("auto_review.enabled", "Automatic review", repo_review, ""),
            "set-auto-rebase": ("auto_rebase.on", "Auto-rebase", None,
                                ": your PRs behind main are rebased at the next check"),
            "set-auto-fix": ("auto_fix.on", "Enable Auto-fix", None,
                             ": each of your PRs gets its own Auto-fix switch, on for a new PR while New PRs"
                             " start with Fix on"),
            "set-auto-push": ("auto_push.on", "Enable Auto-push", None,
                              ": each of your PRs with Auto-fix on gets its own Auto-push switch, as you left it"),
            "set-auto-merge": ("auto_merge.on", "Merge", None,
                               ": each of your PRs into main is merged once it is approved and green, with nothing "
                               "open on its card"),
            "set-mine-review": ("auto_review.mine.on", "Auto review for My PRs", None,
                                ": your PRs new or pushed since their last review are queued at the next check"),
            "set-ticket-plan": ("tickets.auto_plan", "My tickets' Plan", None,
                                ": your sprints' To Do tickets nobody is on are planned, in the working hours"),
            "set-ticket-build": ("tickets.auto_build", "My tickets' Build", None,
                                 ": every ready plan is built by itself, in the working hours"),
            "set-ticket-full": ("tickets.auto_full", "My tickets' Fully automatic", None,
                                ": the tickets that follow it get Auto-fix and Auto-push on their PRs")}


# the pages' switches by the names pr-watch-ctl.sh gives them ("auto-fix" of auto-fix-on), each as settings.log names
# the switch a page flipped ("dashboard: Auto-fix switch")
PAGE_NAMES = {"auto-review": "Automatic review", "notify": "Notifications", "auto-rebase": "Auto-rebase",
              "auto-fix": "Auto-fix", "auto-push": "Auto-push", "auto-merge": "Merge", "mine-review": "My PRs Auto review",
              "ticket-plan": "My tickets' Plan", "ticket-build": "My tickets' Build",
              "ticket-full": "My tickets' Fully automatic"}


def put(raw: Dict[str, Any], key: str, value: Any) -> None:
    """Sets the dotted `key` ("auto_review.mine.on") in raw, a dict made on the way where there is none."""
    *parents, last = key.split(".")
    for part in parents:
        raw[part] = dict(raw[part]) if isinstance(raw.get(part), dict) else {}
        raw = raw[part]
    raw[last] = value


def flip(raw: Dict[str, Any], action: str, on: bool, name: Optional[str] = None) -> str:
    """Sets the switch in raw (config.json as read) and returns the line to print; an unknown repo exits."""
    key, words, setter, more = SWITCHES[action]
    if name is None:
        put(raw, key, on)
        return f"{words} on{more}" if on else f"{words} off"
    hits = [entry for entry in raw.get("repos") or [] if entry.get("name") == name or entry.get("repo") == name]
    if setter is None:
        raise SystemExit(f"{words} has no switch per repo")
    if not hits:
        raise SystemExit(f"unknown repo {name}")
    setter(hits[0], on)
    return f"{words} {'on' if on else 'off'} for {name}"
