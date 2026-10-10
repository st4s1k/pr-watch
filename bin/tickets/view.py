"""My tickets' words: the kept read (read.py) as the tab draws it (dashboard/ui/mytickets/). One heading per active
sprint, "Sprint 42" and "ends Wed 14 Oct · 9", the one that ends first first; then the fold "Later", "Sprint 43
and backlog · 3": future sprints and no sprint, closed. A closed sprint does not count (search.sprint()). Without a
sprint field, one list with no heading. In a group: tickets that ask you first, then running, then with a PR, then the rest in
Jira's rank (ORDER). Each row: key, title (its hover: the parent and the type), status and its tone, points,
priority, and what happens now: PR Watch's own session on it (own.py: "Plan ready · 4 criteria" and Build it, "Waits
for ABC-11's PR"; its card, card.py), else
who is on it (who.py, in WORDS: "PR #194 · on My PRs", a link to its card; "Your session is on it"; "You claimed it";
"Branch ABC-123-void on origin"), else Start on a To Do ticket. A row's ⋯ menu: Start in my session, or Open terminal
on the session it opened (mysession.py)."""
from __future__ import annotations

import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from tickets import own, search, who  # noqa: E402

TONES = {"to do": "todo", "in progress": "prog", "in review": "rev"}   # by the status's name; others muted
HIGH = {"highest", "high"}                             # priorities shown amber
# what happens now (own.py's kinds, then who.py's), in a group's order; the rest after
ORDER = {"asks": 0, "stopped": 0, "running": 1, "pr": 2, "teammate": 2, "waits": 2}


def points(value: float | None) -> str:
    """"8 pts", "1 pt", "2.5 pts"; "" for none."""
    if value is None:
        return ""
    shown = f"{value:g}"
    return f"{shown} pt" if shown == "1" else f"{shown} pts"


WORDS = {   # who.KINDS: what the row says of each, from what the facts hold, now, and the story when it is the story's
    "pr": lambda pr, now, story: {"text": f"PR #{pr['number']} · on My PRs",
                                  "href": f"#my-prs/{pr['repo']}/{pr['number']}"},
    "session": lambda name, now, story: {"text": f"Your session is on {story or 'it'}", "title": name or ""},
    "claim": lambda claim, now, story: {"text": f"You claimed {story or 'it'}",
                                        "title": f"Claimed {told(claim['at'], now)} by {claim['by']}"},
    "work": lambda key, now, story: {"text": f"Your WORK.md for {key}", "title": "In your tickets folder"},
    "teammate": lambda pr, now, story: {"text": f"PR #{pr['number']} by {pr['author']}",
                                        "href": f"#{pr['repo']}/{pr['number']}"},
    "branch": lambda found, now, story: {"text": f"Branch {found[0]['branch']} on origin",
                                         "title": " · ".join(f"{one['repo']}: {one['branch']}" for one in found)},
}


def now_line(on: tuple | None, now: datetime) -> dict | None:
    """What happens now, as the row says it: {kind, text, href (a link on the page) or title (a hover)}. on: (kind,
    what, the story or None) of who.first(), or None."""
    if not on:
        return None
    kind, what, story = on
    return {"kind": kind, **WORDS[kind](what, now, story)}


def line(row: dict, on: tuple | None, now: datetime, mine: dict | None = None, menu: list | None = None) -> dict:
    """One row's words; mine: own.lines()' while PR Watch's session is on the ticket, its button the row's and its card
    (card.py) the one a click on the row opens, else None; menu: its ⋯ menu's items (mysession.menus())."""
    parent = row.get("parent")
    hover = " · ".join(part for part in (f"{parent['key']}: {parent['title']}" if parent else "", row.get("type")) if part)
    said = dict(mine or {}) or now_line(on, now)
    shown = said.pop("card", None) if said else None
    act = said.pop("button", None) if said else \
        own.button("Start", own.START) if row.get("category") == search.TODO else None
    return {"key": row["key"], "title": row["title"], "url": row["url"], "hover": hover, "status": row["status"],
            "tone": TONES.get(row["status"].strip().lower(), ""), "points": points(row.get("points")),
            "priority": row.get("priority") or "", "high": (row.get("priority") or "").strip().lower() in HIGH,
            "now": said, "button": act, "card": shown, "menu": menu or []}


def ordered(rows: list) -> list:
    """The lines of a group: by what happens now (ORDER), then in Jira's rank (the order read)."""
    return [one for _, one in sorted(enumerate(rows), key=lambda pair: (ORDER.get((pair[1]["now"] or {}).get("kind") or "",
                                                                                 len(ORDER)), pair[0]))]


def heading(sprint: dict, count: int, now: datetime) -> str:
    """"ends Tue 14 Oct · 9", or "9" when Jira gives no end."""
    end = search.moment(sprint.get("end"))
    return f"ends {clock.day(end, now)} · {count}" if end else str(count)


def groups(read: dict, lines: dict, now: datetime) -> tuple:
    """([{"title", "note", "rows"}] of the active sprints, the Later fold {"note", "rows"} or None)."""
    rows = read.get("rows") or []
    if not read.get("sprints"):
        return ([{"title": "", "note": "", "rows": ordered([lines[one["key"]] for one in rows])}] if rows else []), None
    active, later, future, backlog = {}, [], [], False
    for one in rows:
        sprint = one.get("sprint") or {}
        if sprint.get("state") == "active":
            active.setdefault(sprint.get("id") or sprint.get("name"), (sprint, []))[1].append(lines[one["key"]])
            continue
        later.append(lines[one["key"]])
        if not sprint.get("name"):
            backlog = True
        elif sprint["name"] not in future:
            future.append(sprint["name"])
    shown = [{"title": sprint.get("name") or "", "note": heading(sprint, len(found), now), "rows": ordered(found)}
             for sprint, found in sorted(active.values(), key=lambda pair: search.soonest(pair[0], "end"))]
    if not later:
        return shown, None
    names = future + (["backlog"] if backlog else [])
    said = names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]
    return shown, {"note": f"{said} · {len(later)}", "rows": ordered(later)}


def told(stamp: str, now: datetime) -> str:
    """When, after a verb: "at 14:41" today, "yesterday 14:41", "on Sat 14:41", "on 26 Sept 14:41"."""
    said = clock.when(stamp, now)
    if " " not in said:
        return "at " + said
    return said if said.startswith(("yesterday", "tomorrow")) else "on " + said


def note(read: dict, login: bool, now: datetime) -> str:
    """The line under the title: where the rows come from, or why there are none."""
    if not login:
        return "Connect Jira to see your tickets."
    if read.get("failedAt"):
        verb = "refused your login" if read.get("refused") else "did not answer"
        return f"Jira {verb} {told(read['failedAt'], now)}"
    if read.get("at"):
        said = "from Jira" if read.get("rows") else "No open ticket of yours, from Jira"
        return f"{said} {told(read['at'], now)}"
    return "Reading Jira…"


def view(read: dict, login: bool, on: dict, now: datetime, mine: dict | None = None, menus: dict | None = None) -> dict:
    """The tab's answer: {"login", "note", "stale" (the rows are an older read's), "refused", "count", "points" (the
    column shows), "groups", "later"}. read: the kept read of the config's site ({} for none); on: who is on each
    ticket, who.facts()' {key: {kind: what}}; mine: {key: own.line()} of the tickets PR Watch's sessions are on;
    menus: {key: its row's menu} (mysession.menus())."""
    read, mine, menus = (read, mine or {}, menus or {}) if login else ({}, {}, {})
    rows = read.get("rows") or []
    lines = {one["key"]: line(one, who.first(on, one["key"], search.story(one)), now, mine.get(one["key"]),
                              menus.get(one["key"])) for one in rows}
    shown, later = groups(read, lines, now)
    return {"login": login, "note": note(read, login, now), "stale": bool(read.get("failedAt") and rows),
            "refused": bool(read.get("refused")), "count": len(rows), "points": bool(read.get("points")),
            "groups": shown, "later": later}
