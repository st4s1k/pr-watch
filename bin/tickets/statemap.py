"""The state map's data, GET /api/map?repo=<name>&number=<n>: where a PR of yours stands, what it went through and
what is left, from the states kept at each check (prkeep.py): the PR's own states only, no ticket step. {"ok", "pr",
"ticket", "story", "prs" (the kept PRs of the ticket), "done" (a row per state reached, in the order first reached:
{"table", "state", "label", "kind" (the owner kind: "session", "app", "you", ...), "first", "last", "count", "by",
"why"}), "now" ({"state", "label", "since", "words", "running": a session or the app works on it, and no "you" waits
on a switch that is off}; Merged on a merged PR), "toGo" ([{"state", "label", "who"}]: the way to Merged, who: an Auto
switch while it is on), "keptFrom" (the oldest move kept), "partial" (the kept moves start after the PR opened)}. Nothing
kept for the PR: 404. GET /api/map?ticket=<KEY>: a ticket's own map, its steps only: the same keys, "ticket" and "title"
for "pr" and "ticket", "prs" ([{"pr", "state", "label"}]: its PRs with their states), "now" and "toGo" of STEP; a story's
({"ok", "story", "title", "subtasks": [{"key", "title", "state", "label", "since"}]}) lists its subtasks, "not started"
for one with nothing kept; 404 for a ticket with no step kept. GET /api/map/diagram?part=pr or step: one part of the
picture, at its own size."""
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
from settings import api as settings  # noqa: E402
from tickets import family, prkeep, prstates, read, reminders, statelayout, states  # noqa: E402

MAP = "/api/map"
SCOPE = ".smap svg"                                    # where the page puts the picture
DIAGRAM = "/api/map/diagram"                           # the PR's picture, one for every PR, lit by the page
RUNNING = ("session", "app")                           # the owner kinds that mean something works on it now
TITLES = {"pr": "A PR's states", "step": "A ticket's steps"}                       # a picture's name for a screen reader, by part
SWITCH_NAMES = {state: settings.switch_name(switch) for state, switch in {   # the PR states an Auto switch takes
    "Merging": "auto_merge", "Behind main": "auto_rebase", "Staged": "auto_push", "Pushing": "auto_push",
    "Fixing": "auto_fix"}.items()}
ENDED = ("Merged", "done")                             # the states nothing works on any more, a PR's and a ticket's
NOT_STARTED = "not started"                            # a subtask of a story with no step kept
OPENED = ("Draft", "In review")                        # the states a PR's history starts in when kept from its opening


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


def diagram(part: str = "pr") -> str:
    """One part of the picture (statelayout.PARTS) at its own size, without its own style: the page colours it."""
    parts = statelayout.ALONE.get(part) or [one for one in statelayout.PARTS if one[0] == part]
    return statedraw.svg(parts, statelayout.SIZE, TITLES[part], style=False, view=statelayout.VIEWS[part])


def picture(query: Dict[str, List[str]]) -> Tuple[int, Dict[str, Any]]:
    """GET diagram: (200, the svg of ?part= (default "pr") and its class rules), or (400, why) for a part with no view."""
    part = (query.get("part") or ["pr"])[0]
    if part not in statelayout.VIEWS:
        return 400, {"ok": False, "message": f"No such part: {part}"}
    return 200, {"ok": True, "svg": diagram(part), "css": diagram_css()}


def _now(table: statemachine.Table, entry: Dict[str, Any], who: str) -> Dict[str, Any]:
    state = entry["state"]
    return {"part": table.name, "state": state, "label": statemachine.label(table, state), "since": entry.get("at"),
            "words": " · ".join(filter(None, [((entry.get("moves") or [{}])[-1]).get("why"), reminders.words(entry)])),
            "running": statemachine.kind(table, state) in RUNNING and who != "you" and state not in ENDED}


def answer(host: Host, state_dir: str, repo: str, number: str) -> Tuple[int, Dict[str, Any]]:
    """GET map: (200, the map of the PR `repo`#`number`), or (404, why) when no state is kept for it."""
    key = f"{repo}#{number}"
    kept = files.read_json(prkeep.path(state_dir)).get(prstates.PR.name) or {}
    entry = kept.get(key)
    if not entry or not entry.get("state"):
        return 404, {"ok": False, "message": f"No states kept for {key}"}
    state, ticket = entry["state"], entry.get("ticket")
    kept_moves = entry.get("moves") or []
    partial = bool(kept_moves) and (kept_moves[0].get("from") is not None or kept_moves[0]["to"] not in OPENED)
    ahead = statemachine.way(prstates.PR, state, "Merged", prstates.SIDE)
    return 200, {"ok": True, "pr": key, "ticket": ticket, "story": read.story_of(state_dir, ticket) if ticket else None,
                 "prs": sorted(name for name, one in kept.items() if ticket and one.get("ticket") == ticket) or [key],
                 "done": statemachine.rows([(prstates.PR, entry)], (prstates.PR.name, state)),
                 "now": _now(prstates.PR, entry, _who(host, state_dir, repo, number, prstates.PR, state)),
                 "taken": statemachine.taken([(prstates.PR, entry)]),
                 "toGo": [{"part": prstates.PR.name, "state": one, "label": statemachine.label(prstates.PR, one),
                           "who": _who(host, state_dir, repo, number, prstates.PR, one)} for one in ahead],
                 "keptFrom": min(one["at"] for one in kept_moves) if kept_moves else None, "partial": partial}


def mark(answer: Dict[str, Any], state_dir: str) -> Dict[str, Any]:
    """My tickets' `answer` with "map" set on each line whose ticket has a step kept, and on a story row when one of
    its subtasks has: the cards' Map link."""
    kept = {key for key, entry in states.steps(state_dir).items() if entry.get("state")}
    for group in answer.get("groups") or []:
        for row in group.get("rows") or []:
            subs = row.get("subtasks") or []
            for line in subs:
                if line["key"] in kept:
                    line["map"] = True
            if row["key"] in kept or any(line.get("map") for line in subs):
                row["map"] = True
    return answer


def _sub(entry: Optional[Dict[str, Any]], row: Dict[str, Any]) -> Dict[str, Any]:
    entry = entry or {}
    state = entry.get("state")
    return {"key": row["key"], "title": row.get("title") or "", "state": state,
            "label": statemachine.label(states.STEP, state) if state else NOT_STARTED, "since": entry.get("at")}


def _story(state_dir: str, key: str, steps: Dict[str, Dict[str, Any]]) -> Optional[Dict[str, Any]]:
    """The map of story `key` from the kept read: a row per subtask, yours then the others'; None when `key` is no
    story there or no subtask of it has a step kept."""
    for head, yours, theirs in family.units(read.kept(state_dir)):
        subs = [_sub(steps.get(row["key"]), row) for row in [*yours, *theirs]]
        if head["key"] == key and any(one["state"] for one in subs):
            return {"ok": True, "story": key, "title": head.get("title") or "", "subtasks": subs}
    return None


def _title(state_dir: str, key: str) -> str:
    data = read.kept(state_dir)
    return next((row.get("title") or "" for row in [*(data.get("rows") or []), *(data.get("family") or [])]
                 if row["key"] == key), "")


def _first(query: Dict[str, List[str]], name: str) -> str:
    return (query.get(name) or [""])[0]


def get(host: Host, state_dir: str, query: Dict[str, List[str]]) -> Tuple[int, Dict[str, Any]]:
    """GET map: a ticket's or story's (?ticket=), else a PR's (?repo=&number=)."""
    if _first(query, "ticket"):
        return ticket(state_dir, _first(query, "ticket"))
    return answer(host, state_dir, _first(query, "repo"), _first(query, "number"))


def _to_done(state: str) -> List[str]:
    """The steps after `state` up to done: through Finishing, the session's delivery, not the check's direct move from
    a PR (a story's: states.STEP)."""
    avoid = ("left", "over")
    if state == "done":
        return []
    through = [] if state == "finishing" else statemachine.way(states.STEP, state, "finishing", avoid)
    if state == "finishing" or through:
        return [*through, "done"]
    return statemachine.way(states.STEP, state, "done", avoid)


def _unrecorded(moves: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """The done rows of the steps before the first one kept, when the kept moves start past Reading: passed, with no
    time ("notRecorded"), since PR Watch did not keep them."""
    first = min(moves, key=lambda one: one["at"])["to"] if moves else None
    if first in (None, "read", "plan"):
        return []
    before = [one for one in ["read", *statemachine.way(states.STEP, "read", first, ("left", "over"))] if one != first]
    return [{"table": states.STEP.name, "state": one, "label": statemachine.label(states.STEP, one),
             "kind": statemachine.kind(states.STEP, one), "first": None, "last": None, "count": 0, "by": "", "why": "",
             "notRecorded": True} for one in before]


def _unrecorded_taken(earlier: List[Dict[str, Any]], moves: List[Dict[str, Any]]) -> List[str]:
    """The moves between the unrecorded steps and into the first one kept ("step:a>b"); none when nothing was unrecorded."""
    if not earlier:
        return []
    chain = [one["state"] for one in earlier]
    return [f"step:{before}>{to}" for before, to in zip(chain, chain[1:] + [moves[0]["to"]])]


def ticket(state_dir: str, key: str) -> Tuple[int, Dict[str, Any]]:
    """GET map?ticket=: (200, the map of the story or ticket `key`: its steps only), or (404, why) when no step is kept."""
    steps = states.steps(state_dir)
    story = _story(state_dir, key, steps)
    if story:
        return 200, story
    entry = steps.get(key)
    if not entry or not entry.get("state"):
        return 404, {"ok": False, "message": f"No states kept for {key}"}
    state, moves = entry["state"], entry.get("moves") or []
    prs = files.read_json(prkeep.path(state_dir)).get(prstates.PR.name) or {}
    earlier = _unrecorded(moves)
    return 200, {"ok": True, "ticket": key, "title": _title(state_dir, key),
                 "done": [*earlier, *statemachine.rows([(states.STEP, entry)], (states.STEP.name, state))],
                 "now": _now(states.STEP, entry, states.STEP.owners[state][0]),
                 "taken": sorted({*statemachine.taken([(states.STEP, entry)]), *_unrecorded_taken(earlier, moves)}),
                 "toGo": [{"part": states.STEP.name, "state": one, "label": statemachine.label(states.STEP, one),
                           "who": states.STEP.owners[one][0]}
                          for one in _to_done(state)],
                 "prs": [{"pr": name, "state": one["state"], "label": statemachine.label(prstates.PR, one["state"])}
                         for name, one in sorted(prs.items()) if one.get("ticket") == key and one.get("state")],
                 "keptFrom": min(one["at"] for one in moves) if moves else None, "partial": bool(earlier)}
