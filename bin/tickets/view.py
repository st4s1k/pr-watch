"""My tickets' words: the kept read (read.py) as the tab draws it (dashboard/ui/mytickets/). The groups go by where the
work is (where()), top to bottom (KINDS): each active sprint open, "Sprint 42 · ends Wed 14 Oct · 9", the one that
ends first first, its Done tickets in a fold under it, "Done · 33"; "Started, no sprint · 2", open: not done outside
an active sprint, and Jira says in progress or your work is on it (STARTED); a fold per future sprint, the soonest
first, "Sprint 43 · starts Mon 19 Oct · 3"; "Backlog · 4"; a fold per past sprint, the newest first, "Sprint 41 ·
ended Mon 28 Sept · 23", the Done tickets whose last sprint it was; "Done, no sprint · 9". Folds start closed.
Without a sprint field, the tickets not done in one list with no heading, then "Done · 9". In a group: tickets that
ask you first, then running, then with a PR, then the rest in Jira's rank (ORDER). Each row: key, title (its hover:
the parent and the type), status and its tone, points, priority, and what happens now: PR Watch's own session on it
(own.py: "Plan ready · 4 criteria" and Build it, "Waits for ABC-11's PR"; its card, card.py), else who is on it
(who.py, in WORDS: "PR #194 · on My PRs", a link to its card; "Your session is on it"; "You claimed it"; "Branch
ABC-123-void on origin"), else Start on a To Do ticket. A row's ⋯ menu: Start in my session, or Open terminal on the
session it opened (mysession.py). A Done ticket's row has neither Start nor a menu."""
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
# what happens now that says the work began: your PR, session, claim or WORK.md, PR Watch's session on it
STARTED = {"pr", "session", "claim", "work", "asks", "running", "stopped"}
KINDS = ("active", "started", "future", "backlog", "past", "done")   # the groups, top to bottom
NAMED = {"started": ("Started, no sprint", False), "backlog": ("Backlog", True), "done": ("Done, no sprint", True)}
SPRINTS = {   # a sprint's group: the row's sprint that names it ("of"), the word before its date and which date, the
    # newest first (else the soonest), folded, and its Done tickets in a fold under it
    "active": {"of": "sprint", "word": "ends", "date": "end", "newest": False, "fold": False, "done": True},
    "future": {"of": "sprint", "word": "starts", "date": "start", "newest": False, "fold": True, "done": False},
    "past": {"of": "past", "word": "ended", "date": "end", "newest": True, "fold": True, "done": False},
}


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
    (card.py) the one a click on the row opens, else None (a Done ticket's work is over: its row leaves it out); menu:
    its ⋯ menu's items (mysession.menus())."""
    parent = row.get("parent")
    hover = " · ".join(part for part in (f"{parent['key']}: {parent['title']}" if parent else "", row.get("type")) if part)
    said = (None if search.done(row) else dict(mine or {})) or now_line(on, now)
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


def started(row: dict, line: dict) -> bool:
    """True when the ticket's work began: Jira says in progress, or what happens now is your work on it (STARTED)."""
    return row.get("category") == search.PROGRESS or (line["now"] or {}).get("kind") in STARTED


PLACES = (   # (kind of KINDS, holds(row, line)): the first that holds is the group a ticket shows in
    ("active", lambda row, line: (row.get("sprint") or {}).get("state") == "active"),   # a Done one: its Done fold
    ("past", lambda row, line: search.done(row) and bool(row.get("past"))),
    ("done", lambda row, line: search.done(row)),       # a Done one in no closed sprint, a future one's too
    ("started", started),
    ("future", lambda row, line: (row.get("sprint") or {}).get("state") == "future"),
    ("backlog", lambda row, line: True),
)


def where(row: dict, line: dict) -> tuple:
    """(kind of KINDS, its sprint or None): the group a ticket shows in (PLACES)."""
    kind = next(kind for kind, holds in PLACES if holds(row, line))
    return kind, row.get(SPRINTS[kind]["of"]) if kind in SPRINTS else None


def ident(sprint: dict) -> object:
    """A sprint's id, its name when Jira gives none."""
    return sprint.get("id") or sprint.get("name")


def dated(kind: str, sprint: dict, count: int, now: datetime) -> str:
    """"ends Tue 14 Oct · 9", "starts Mon 19 Oct · 3", "ended Mon 28 Sept · 23"; "9" when Jira gives no date."""
    shape = SPRINTS[kind]
    moment = search.moment(sprint.get(shape["date"]))
    return f"{shape['word']} {clock.day(moment, now)} · {count}" if moment else str(count)


def place(kind: str, sprint: dict) -> tuple:
    """A sprint group's place among its kind's: by its date (SPRINTS), then its id."""
    shape = SPRINTS[kind]
    return search.ended(sprint) if shape["newest"] else search.soonest(sprint, shape["date"])


def group(ident: str, title: str, note: str, rows: list, lines: dict, fold: bool) -> dict:
    """{"id" (a fold's, kept open across reloads by the tab), "title", "note", "rows" (ordered()), "fold" (closed
    until you open it)}."""
    return {"id": ident, "title": title, "note": note, "rows": ordered([lines[one["key"]] for one in rows]),
            "fold": fold}


def done_fold(key: str, rows: list, lines: dict) -> list:
    """The Done tickets of a group in a fold under it, "Done · 33"; none without any."""
    return [group(key, "Done", str(len(rows)), rows, lines, True)] if rows else []


def sprinted(kind: str, sprint: dict, rows: list, lines: dict, now: datetime) -> list:
    """A sprint's groups (SPRINTS): an active one open, its Done tickets in a fold under it; another one folded."""
    shape, key = SPRINTS[kind], ident(sprint)
    left, done = search.split(rows) if shape["done"] else (rows, [])
    return [group(f"{kind}:{key}", sprint.get("name") or "", dated(kind, sprint, len(left), now), left, lines,
                  shape["fold"])] + done_fold(f"done:{key}", done, lines)


def plain(rows: list, lines: dict) -> list:
    """Without a sprint field: the tickets not done in one list with no heading, then the Done ones folded."""
    left, done = search.split(rows)
    return ([group("open", "", "", left, lines, False)] if left else []) + done_fold("done", done, lines)


def groups(read: dict, lines: dict, now: datetime) -> list:
    """The tab's groups, top to bottom (KINDS; group()'s), empty ones left out."""
    rows = read.get("rows") or []
    if not read.get("sprints"):
        return plain(rows, lines)
    found = {kind: {} for kind in KINDS}                  # {kind: {its sprint's id: (sprint, [rows])}}
    for one in rows:
        kind, sprint = where(one, lines[one["key"]])
        found[kind].setdefault(ident(sprint) if sprint else None, (sprint, []))[1].append(one)
    shown = []
    for kind in KINDS:
        if kind in NAMED:
            title, fold = NAMED[kind]
            shown += [group(kind, title, str(len(held)), held, lines, fold) for _, held in found[kind].values()]
            continue
        newest = SPRINTS[kind]["newest"]
        for sprint, held in sorted(found[kind].values(), key=lambda pair: place(kind, pair[0]), reverse=newest):
            shown += sprinted(kind, sprint, held, lines, now)
    return shown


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
        said = "from Jira" if search.not_done(read.get("rows") or []) else "No open ticket of yours, from Jira"
        return f"{said} {told(read['at'], now)}"
    return "Reading Jira…"


def view(read: dict, login: bool, on: dict, now: datetime, mine: dict | None = None, menus: dict | None = None) -> dict:
    """The tab's answer: {"login", "note", "stale" (the rows are an older read's), "refused", "count" (the tickets not
    done), "points" (the column shows), "groups" (groups())}. read: the kept read of the config's site ({} for none);
    on: who is on each ticket, who.facts()' {key: {kind: what}}; mine: {key: own.line()} of the tickets PR Watch's
    sessions are on; menus: {key: its row's menu} (mysession.menus())."""
    read, mine, menus = (read, mine or {}, menus or {}) if login else ({}, {}, {})
    rows = read.get("rows") or []
    lines = {one["key"]: line(one, who.first(on, one["key"], search.story(one)), now, mine.get(one["key"]),
                              menus.get(one["key"])) for one in rows}
    return {"login": login, "note": note(read, login, now), "stale": bool(read.get("failedAt") and rows),
            "refused": bool(read.get("refused")), "count": len(search.not_done(rows)),
            "points": bool(read.get("points")), "groups": groups(read, lines, now)}
