"""The state map's data, GET /api/map?repo=<name>&number=<n>: where a PR of yours stands, what it went through and
what is left, from the states kept at each check (prkeep.py) and, for a PR with a ticket, the ticket's step
(states.py). {"ok", "pr", "ticket", "story", "prs" (the kept PRs of the ticket), "done" (a row per state reached, in the
order first reached: {"table", "state", "label", "kind" (the owner kind: "session", "app", "you", ...), "first",
"last", "count", "by", "why"}), "now" ({"state", "label", "since", "words", "running": a session or the app works on
it, and no "you" waits on a switch that is off; on a merged PR, the ticket's step while it finishes), "toGo"
([{"state", "label", "who"}]: the way to Merged, then the ticket's finish; who: an Auto switch while it is on),
"keptFrom" (the oldest move kept), "partial" (the kept moves start after the PR opened)}. Nothing kept for the PR:
404."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from automerge import api as automerge  # noqa: E402
from core import files, statedraw, statemachine  # noqa: E402
from core.host import Host  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase  # noqa: E402
from tickets import prkeep, prstates, read, statelayout, statepage, states  # noqa: E402

MAP = "/api/map"
SCOPE = ".smap svg"                                    # where the page puts the picture
DIAGRAM = "/api/map/diagram"                           # the ticket's picture, one for every PR, lit by the page
RUNNING = ("session", "app")                           # the owner kinds that mean something works on it now
FINISH = ("finishing", "done")                         # the ticket's steps after its PR merged
SWITCH_NAMES = {"Merging": "Auto-merge", "Behind main": "Auto-rebase", "Staged": "Auto-push", "Pushing": "Auto-push",
                "Fixing": "Auto-fix"}                  # the PR states an Auto switch takes
OPENED = ("Draft", "In review")                        # the states a PR's history starts in when kept from its opening


def _step(state_dir: str, ticket: Optional[str]) -> Dict[str, Any]:
    """The ticket's kept step ({} for a PR with no ticket or none kept)."""
    return (files.read_json(states.path(state_dir)).get(states.STEP.name) or {}).get(ticket) or {} if ticket else {}


def _kind(table: statemachine.Table, state: str) -> str:
    return (table.owners.get(state) or ("", ""))[1]


def _rows(entries: List[Tuple[statemachine.Table, Dict[str, Any]]], now: Optional[Tuple[str, str]]) -> List[Dict[str, Any]]:
    """One row per state the moves reached, in the order first reached, by time; the one `now` ((table name, state))
    is not done."""
    moves = sorted(((one["at"], table, one) for table, entry in entries for one in entry.get("moves") or []),
                   key=lambda found: found[0])
    rows: Dict[Tuple[str, str], Dict[str, Any]] = {}
    for at, table, one in moves:
        row = rows.setdefault((table.name, one["to"]), {"table": table.name, "state": one["to"],
                                                         "label": statemachine.label(table, one["to"]),
                                                         "kind": _kind(table, one["to"]), "first": at,
                                                         "count": 0})
        row.update(last=at, count=row["count"] + 1, by=one["by"], why=one["why"])
    return [row for key, row in rows.items() if key != now]


def _who(host: Host, state_dir: str, repo: str, number: str, table: statemachine.Table, state: str) -> str:
    """Who takes the state's step: an Auto switch while it is on, else "you", else the table's words for its owner."""
    config = dict(host.config(), state_dir=state_dir)
    switches = {"Merging": automerge.on(config), "Behind main": rebase.on(config),
                "Staged": fixpush.enabled(config) and fixpush.on(state_dir, repo, number),
                "Pushing": fixpush.enabled(config) and fixpush.on(state_dir, repo, number),
                "Fixing": myprs.auto_fix_on(config, repo, number)}
    if table is prstates.PR and state in switches:
        return SWITCH_NAMES[state] if switches[state] else "you"
    return (table.owners.get(state) or ("",))[0]


def diagram_css() -> str:
    """The picture's class rules, under `.smap svg` where the page inlines it and colours it (ui/statemap/mapdiagram.css)."""
    return statedraw.scoped_rules(SCOPE)


def diagram() -> str:
    """The ticket's picture as statepage draws it for the docs, without its own style: the page colours it."""
    return statepage.picture(page=False)


def _taken(entries: List[Tuple[statemachine.Table, Dict[str, Any]]]) -> List[str]:
    """The moves the PR and its ticket made, "<table>:<from>><to>", as an arrow of the picture names them."""
    return sorted({f"{table.name}:{one['from'] or ''}>{one['to']}" for table, entry in entries
                   for one in entry.get("moves") or []})


def _now(table: statemachine.Table, entry: Dict[str, Any], who: str) -> Dict[str, Any]:
    state = entry["state"]
    return {"part": table.name, "state": state, "label": statemachine.label(table, state), "since": entry.get("at"),
            "words": ((entry.get("moves") or [{}])[-1]).get("why") or "",
            "running": _kind(table, state) in RUNNING and who != "you"}


def answer(host: Host, state_dir: str, repo: str, number: str) -> Tuple[int, Dict[str, Any]]:
    """GET map: (200, the map of the PR `repo`#`number`), or (404, why) when no state is kept for it."""
    key = f"{repo}#{number}"
    kept = files.read_json(prkeep.path(state_dir)).get(prstates.PR.name) or {}
    entry = kept.get(key)
    if not entry or not entry.get("state"):
        return 404, {"ok": False, "message": f"No states kept for {key}"}
    ticket = entry.get("ticket")
    step = _step(state_dir, ticket)
    merged = entry["state"] == "Merged"
    finishing = merged and step.get("state") == "finishing"
    now = _now(states.STEP, step, "") if finishing else None if merged else _now(
        prstates.PR, entry, _who(host, state_dir, repo, number, prstates.PR, entry["state"]))
    reached = {one["to"] for one in step.get("moves") or []}
    ahead = [(prstates.PR, state) for state in statemachine.way(prstates.PR, entry["state"], "Merged", prstates.SIDE)]
    ahead += [(states.STEP, state) for state in FINISH if ticket and state not in reached]
    kept_moves = entry.get("moves") or []
    moves = [one["at"] for one in kept_moves + (step.get("moves") or [])]
    partial = bool(kept_moves) and (kept_moves[0].get("from") is not None or kept_moves[0]["to"] not in OPENED)
    current = (states.STEP.name, "finishing") if finishing else None if merged else (prstates.PR.name, entry["state"])
    return 200, {"ok": True, "pr": key, "ticket": ticket, "story": read.story_of(state_dir, ticket) if ticket else None,
                 "prs": sorted(name for name, one in kept.items() if ticket and one.get("ticket") == ticket) or [key],
                 "done": _rows([(prstates.PR, entry), (states.STEP, step)], current), "now": now,
                 "taken": _taken([(prstates.PR, entry), (states.STEP, step)]),
                 "toGo": [{"part": table.name, "state": state, "label": statemachine.label(table, state),
                           "who": _who(host, state_dir, repo, number, table, state)} for table, state in ahead],
                 "keptFrom": min(moves) if moves else None, "partial": partial}
