"""The switches the dashboard, the menu-bar panel and pr-watch-ctl.sh flip in config.json (prwatch.py set-auto-review,
set-auto-rebase, set-auto-fix, set-auto-push, set-auto-merge, set-mine-review): Automatic review, everywhere or for
one repo, and Auto-rebase, Auto-fix, Auto-push, Auto-merge (bin/automerge/) and Private review (bin/minereview.py),
everywhere only; Plan by itself, Build by itself and Fully automatic (set-ticket-plan, …: bin/tickets/flow.py), off by
default. Each switch's key and name are its row in the table (switchhelp.py). A repo's switch is on unless turned off
there: on is not written. Every switch is kept as `{"on": …}`: on() is the one reader; moved() and moves() read a config
from before (a boolean, auto_review's `enabled`), which an update moves once (save.py move_switches())."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings import switchhelp  # noqa: E402

OLD = ("notifications", "auto_approve", "suggest_conflicts", "investigate_checks")   # kept as a boolean before


def moved(raw: Any) -> Any:
    """A copy of `raw` (config.json as saved) with each older shape in the new one: a boolean of OLD becomes
    {"on": it}; auto_review's `enabled` becomes `on` (an `on` already there wins). Anything else as it is."""
    if not isinstance(raw, dict):
        return raw
    found = dict(raw)
    for key in OLD:
        if isinstance(found.get(key), bool):
            found[key] = {"on": found[key]}
    review = found.get("auto_review")
    if isinstance(review, dict) and "enabled" in review:
        found["auto_review"] = {**{key: value for key, value in review.items() if key != "enabled"},
                                "on": review.get("on", review["enabled"])}
    return found


def moves(raw: Any) -> List[Tuple[str, Any, Any]]:
    """What moved() changes in `raw`, each (key, old value, new value), for settings.log."""
    after = moved(raw)
    if not isinstance(raw, dict):
        return []
    found: List[Tuple[str, Any, Any]] = [(key, raw[key], after[key]) for key in OLD if key in raw and after[key] != raw[key]]
    if after.get("auto_review") != raw.get("auto_review"):
        found.append(("auto_review.enabled", raw["auto_review"]["enabled"], "auto_review.on"))
    return found


def on(config: Dict[str, Any], switch_id: str) -> bool:
    """THE reader of a switch kept in config.json (`config` as saved or expanded): its row's key read as {"on": …},
    else the row's default."""
    switch = switchhelp.row(switch_id)
    value: Any = moved(config)
    for part in (switch.key or "").split("."):
        value = value.get(part) if isinstance(value, dict) else None
    return value if isinstance(value, bool) else switchhelp.default_of(switch)


def repo_review(entry: Dict[str, Any], on: bool) -> None:
    if on:
        entry.pop("auto_review", None)
    else:
        entry["auto_review"] = False


# action: (the switch's row in the table, bin/settings/switchhelp.py: its key, name and words; a repo's setter (None: none per repo))
SWITCHES = {"set-auto-review": ("auto_review", repo_review), "set-auto-rebase": ("auto_rebase", None),
            "set-auto-fix": ("auto_fix", None), "set-auto-push": ("auto_push", None),
            "set-auto-merge": ("auto_merge", None), "set-mine-review": ("mine_review", None),
            "set-ticket-plan": ("ticket_plan", None), "set-ticket-build": ("ticket_build", None),
            "set-ticket-full": ("ticket_full", None)}


# the pages' switches by the names pr-watch-ctl.sh gives them ("auto-fix" of auto-fix-on), each its row in the table
PAGE_NAMES = {"auto-review": "auto_review", "notify": "notifications", "auto-rebase": "auto_rebase",
              "auto-fix": "auto_fix", "auto-push": "auto_push", "auto-merge": "auto_merge",
              "mine-review": "mine_review", "ticket-plan": "ticket_plan", "ticket-build": "ticket_build",
              "ticket-full": "ticket_full"}


def page_name(page_action: str) -> Optional[str]:
    """The name settings.log gives the switch a page flipped ("dashboard: Auto-fix switch"), or None."""
    return switchhelp.name(PAGE_NAMES[page_action]) if page_action in PAGE_NAMES else None


def put(raw: Dict[str, Any], key: str, value: Any) -> None:
    """Sets the dotted `key` ("auto_review.mine.on") in raw, a dict made on the way where there is none."""
    *parents, last = key.split(".")
    for part in parents:
        raw[part] = dict(raw[part]) if isinstance(raw.get(part), dict) else {}
        raw = raw[part]
    raw[last] = value


def flip(raw: Dict[str, Any], action: str, on: bool, name: Optional[str] = None) -> str:
    """Sets the switch in raw (config.json as read) and returns the line to print; an unknown repo exits."""
    switch_id, setter = SWITCHES[action]
    switch = switchhelp.row(switch_id)
    if name is None:
        put(raw, str(switch.key), on)
        return f"{switch.name} on. {switch.short}" if on else f"{switch.name} off"
    hits = [entry for entry in raw.get("repos") or [] if entry.get("name") == name or entry.get("repo") == name]
    if setter is None:
        raise SystemExit(f"{switch.name} has no switch per repo")
    if not hits:
        raise SystemExit(f"unknown repo {name}")
    setter(hits[0], on)
    return f"{switch.name} {'on' if on else 'off'} for {name}"
