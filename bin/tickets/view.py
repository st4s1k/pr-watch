"""My tickets' words: the kept read (read.py) as the tab draws it (dashboard/ui/mytickets/). The groups go by where the
work is (where()), top to bottom (KINDS): each active sprint open, "Sprint 42 · ends Wed 14 Oct · 9", the one that
ends first first, its Done tickets in a fold under it, "Done · 33"; "Started, outside this sprint · 2", open: not done outside
an active sprint, and Jira says in progress or your work is on it (STARTED); a fold per future sprint, the soonest
first, "Sprint 43 · starts Mon 19 Oct · 3"; "Backlog · 4"; a fold per past sprint, the newest first, "Sprint 41 ·
ended Mon 28 Sept · 23", the Done tickets whose last sprint it was; "Done, no sprint · 9". Folds start closed.
Without a sprint field, the tickets not done in one list with no heading, then "Done · 9". A story goes as one unit
with its subtasks under it (family.py), placed by the story's row (a Done subtask's whose story was not read: by the
subtask), started when any of its rows of yours began; its subtasks show in its card, never under it. The counts
count your tickets. In a group: tickets that ask you first (a session, or a Jira move asked of you), then running, then
with a PR, then the rest in Jira's rank (ORDER; a story by the first of its rows). Each row: key, title (its hover:
the parent and the type), status and its tone, points, priority, and what happens now: PR Watch's own session on it
(own.py: "You: its plan is ready, 4 criteria. Build it starts the build.", with Build it on a row that is not running
yet, "Nothing for you now: it waits for ABC-11's PR."; a running session's row has "onPrs" and no button; its card,
card.py), else who is on it
(who.py, in WORDS: "PR #194 · on My PRs", a link to its card; "Your session is on it"; "You claimed it"; "Branch
ABC-123-void on origin"), else Start on a To Do ticket. A subtask's row has no Start or Resume: its story's row has
them (storystart.py). A row that is someone else's (a story of your subtasks, or its other subtasks) is grey and
says whose it is (THEIRS), "Nobody" for none. A unit that starts nothing says why, with nothing else to say
(family.held(), HELD): a story of yours on its row, "No subtask of yours"; your subtasks of someone else's story on
theirs, "Story is Ana Lopes's". A row's ⋯ menu: Start in my session, or Open terminal on the session it opened
(mysession.py), never a subtask's. A Done ticket's row has neither Start nor a menu."""
from __future__ import annotations

import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from tickets import family, own, search, triage, who  # noqa: E402

# a status's tone by Jira's own category, so any team's names work: To Do grey, started blue, Done green (its title
# muted); none for another; a started one whose name holds a word of NAMED_TONES has that word's tone
TONES = {search.TODO: "todo", search.PROGRESS: "prog", search.DONE: "done"}
NAMED_TONES = (("review", "rev"), ("block", "block"))   # In Review purple, Blocked red
# the priorities as Jira shows them: their arrow and tone (red, amber, the text's; none: muted); others as they are
PRIORITIES = {"highest": ("⇈", "highest"), "high": ("↑", "high"), "medium": ("=", "medium"), "low": ("↓", ""),
              "lowest": ("⇊", "")}
# what happens now (own.py's kinds, then who.py's), in a group's order; the rest after
ORDER = {"asks": 0, "stopped": 0, "running": 1, "pr": 2, "teammate": 2, "waits": 2}
# what happens now that says the work began: your PR, session, claim or WORK.md, PR Watch's session on it
STARTED = {"pr", "session", "claim", "work", "asks", "running", "stopped"}
KINDS = ("active", "started", "future", "backlog", "past", "done")   # the groups, top to bottom
DONE_PLACES = {"past", "done"}                         # groups of Done tickets: they count them, the others the open
THEIRS = {"kind": "theirs", "tone": "", "title": "Not yours: PR Watch leaves it alone"}   # a row someone else's
NOBODY = "Nobody"                                      # THEIRS' words for a ticket nobody has
HELD = {"kind": "held", "tone": "", "title": "PR Watch starts nothing here"}   # a unit that starts nothing: why
NAMED = {"started": ("Started, outside this sprint", False), "backlog": ("Backlog", True), "done": ("Done, no sprint", True)}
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


def act_of(row: dict, mine: dict | None, on_it: bool, heads: dict) -> dict | None:
    """The row's one button: PR Watch's words' (mine: own.py's or Plan's queue; Start or Resume never on a subtask);
    else a story's Start or Resume (heads: storystart.buttons()), whoever is on the story itself; else, with nobody on
    it (on_it), Start on a To Do ticket that is no subtask. None on a Done ticket."""
    if search.done(row):
        return None
    if mine:
        act = mine.pop("button", None)
        return None if search.story(row) and (act or {}).get("act") == own.START else act
    if row["key"] in heads:
        return heads[row["key"]]
    return own.button("Start", own.START) if not on_it and row.get("category") == search.TODO \
        and not search.story(row) else None


def tone(row: dict) -> str:
    """The status's tone: by its category (TONES), a started one by a word of its name (NAMED_TONES); "" for none."""
    kind = TONES.get(row.get("category") or "", "")
    name = row["status"].lower()
    return next((named for word, named in NAMED_TONES if word in name), kind) if kind == "prog" else kind


def priority(name: str) -> dict:
    """The priority's words and tone (PRIORITIES): "↑ High" amber; another name as it is, muted."""
    arrow, ptone = PRIORITIES.get(name.strip().lower(), ("", ""))
    return {"priority": f"{arrow} {name}" if arrow else name, "ptone": ptone}


def side(row: dict) -> dict:
    """What the side column shows of the ticket besides its row's words: type, sprint, points, the assignee (your Jira
    name for your own row, which has none, "" when Jira did not give it; "Nobody" for ""; none for a story not read), the parent with its link, the
    description in Jira's format."""
    parent = row.get("parent")
    return {"type": row.get("type") or "", "sprint": (row.get("sprint") or {}).get("name") or "",
            "points": f"{row['points']:g}" if row.get("points") is not None else "",
            "assignee": row.get("me", "") if "assignee" not in row else "" if row.get("stub") else (row["assignee"] or NOBODY),
            "parent": {**parent, "url": row["url"].rsplit("/", 1)[0] + "/" + parent["key"]} if parent else None,
            "doc": row.get("descriptionDoc")}


def drawn(row: dict, said: dict | None, act: dict | None, shown: dict | None, menu: list | None,
          jira: dict | None = None, on_prs: str | None = None) -> dict:
    """A row as the tab draws it: its facts' words, what happens now (said), its button, card and ⋯ menu, what
    its Jira moves say ("jira": move.said()'s {"text", "ask"}, None for none), and, while PR Watch's session runs,
    "onPrs", the link to its card on My PRs (own.handed()), and "side" (side()), what the side column shows."""
    parent = row.get("parent")
    hover = " · ".join(part for part in (f"{parent['key']}: {parent['title']}" if parent else "", row.get("type"))
                       if part)
    return {"key": row["key"], "title": row["title"], "url": row["url"], "hover": hover, "status": row["status"],
            "tone": tone(row), "points": points(row.get("points")), **priority(row.get("priority") or ""),
            "now": said, "button": act, "card": shown, "menu": menu or [], "jira": jira, "side": side(row),
            **({"onPrs": on_prs} if on_prs else {})}


def later(row: dict, now: datetime) -> dict:
    """{"later": "Starts by itself when Sprint 43 begins, Mon 19 Oct."} for a To Do ticket of a future sprint, the card's
    muted line (Plan takes only tickets of an active sprint; Start moves it into one), else {}."""
    sprint = row.get("sprint") or {}
    if sprint.get("state") != "future" or row.get("category") != search.TODO:
        return {}
    moment = search.moment(sprint.get("start"))
    return {"later": f"Starts by itself when {sprint.get('name')} begins" + (f", {clock.day(moment, now)}." if moment else ".")}


def line(row: dict, on: tuple | None, now: datetime, mine: dict | None = None, menu: list | None = None,
         heads: dict | None = None, jira: dict | None = None) -> dict:
    """One row's words; mine: own.lines()' while PR Watch's session is on the ticket, its button the row's and its card
    (card.py) the one a click on the row opens, else None (a Done ticket's work is over: its row leaves it out, and
    says nothing happens now); menu:
    its ⋯ menu's items (mysession.menus()); heads: act_of()'s; jira: the row's Jira moves (drawn())."""
    finished = search.done(row)
    own_words = None if finished else dict(mine or {}) or None
    if own_words and own_words.get("delivered"):         # its delivery is done: no ⋯ menu, it sits in the Done fold
        menu = None
    shown = own_words.pop("card", None) if own_words else None
    on_prs = own_words.pop("onPrs", None) if own_words else None
    act = act_of(row, own_words, bool(on), heads or {})
    return dict(drawn(row, None if finished else own_words or now_line(on, now), act, shown, menu, jira, on_prs), **later(row, now))


def theirs(row: dict, mine: dict | None = None, menu: list | None = None, heads: dict | None = None,
           jira: dict | None = None, sorting: str = "") -> dict:
    """The grey row of a ticket someone else's: whose it is (THEIRS), or `sorting` (triage.words()) for a subtask nobody
    has, or "Queued · 1st" on a story Plan starts next (mine); a story of your subtasks keeps its Start or Resume
    (heads) and its menu."""
    whose = None if row.get("stub") else dict(THEIRS, text=row.get("assignee") or sorting or NOBODY)   # not read
    said = dict(mine) if mine else whose
    act = None if mine else (heads or {}).get(row["key"])
    return dict(drawn(row, said, act, None, menu, jira), theirs=True)


def rank(shown: dict) -> int:
    """A line's place by what happens now (ORDER), a move asked of you or one Jira has no path for first; a story's,
    the first of it and its subtasks."""
    return min(0 if (one.get("jira") or {}).get("ask") or (one.get("jira") or {}).get("stuck")
               else ORDER.get((one["now"] or {}).get("kind") or "", len(ORDER))
               for one in [shown, *shown.get("subtasks", [])])


def ordered(rows: list) -> list:
    """The lines of a group: by what happens now (rank()), then in Jira's rank (the order read)."""
    return [one for _, one in sorted(enumerate(rows), key=lambda pair: (rank(pair[1]), pair[0]))]


def started(row: dict, line: dict) -> bool:
    """True when the ticket's work began: Jira says in progress, or what happens now is your work on it (STARTED)."""
    return row.get("category") == search.PROGRESS or (line["now"] or {}).get("kind") in STARTED


PLACES = (   # (kind of KINDS, holds(row, began)): the first that holds is the group a ticket shows in
    ("active", lambda row, began: (row.get("sprint") or {}).get("state") == "active"),   # a Done one: its Done fold
    ("past", lambda row, began: search.done(row) and bool(row.get("past"))),
    ("done", lambda row, began: search.done(row)),     # a Done one in no closed sprint, a future one's too
    ("started", lambda row, began: began),
    ("future", lambda row, began: (row.get("sprint") or {}).get("state") == "future"),
    ("backlog", lambda row, began: True),
)


def where(row: dict, began: bool) -> tuple:
    """(kind of KINDS, its sprint or None): the group a ticket shows in (PLACES); began: started() of its unit."""
    kind = next(kind for kind, holds in PLACES if holds(row, began))
    return kind, row.get(SPRINTS[kind]["of"]) if kind in SPRINTS else None


def anchor(unit: tuple) -> dict:
    """The row a unit (family.units()') is placed by: its story's, or for a story not read its first subtask not done
    (else its first)."""
    head, yours, _ = unit
    return next((row for row in yours if not search.done(row)), yours[0]) if head.get("stub") else head


def began(unit: tuple, lines: dict) -> bool:
    """True when the work of any row of the unit that is yours began (started()), its story's included."""
    return any(started(row, lines[row["key"]]) for row in rows_of(unit, lines))


def rows_of(unit: tuple, lines: dict) -> list:
    """The rows of the unit that are yours: the story's when it is, and your subtasks."""
    head, yours, _ = unit
    return [row for row in [head, *yours] if not lines[row["key"]].get("theirs")]


def over(row: dict, lines: dict) -> bool:
    """True when the ticket's work is over: Jira says Done, or PR Watch's delivery of it is done (own.py's "delivered")."""
    return search.done(row) or bool((lines[row["key"]]["now"] or {}).get("delivered"))


def counted(units: list, lines: dict, done: bool = False) -> int:
    """How many of your tickets the units hold, the Done ones (done) or those not done."""
    return sum(over(row, lines) == done for unit in units for row in rows_of(unit, lines))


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


def story_line(unit: tuple, lines: dict) -> dict:
    """A unit's line: a ticket's with subtasks, whoever's, has "subtasks" (yours ordered(), then the others; its card
    draws them); a ticket with none, its line."""
    head, yours, others = unit
    if not yours and not others:
        return lines[head["key"]]
    story, subtasks = lines[head["key"]], ordered([lines[row["key"]] for row in yours])
    work = next((one for one in subtasks if (one["now"] or {}).get("label")), None)   # a session on one of them
    if work and not story["now"]:                        # its story's row says it too, the subtask's key in its hover
        story = dict(story, now=dict(work["now"], title=" \u00b7 ".join(part for part in (
            work["key"], work["now"].get("title")) if part), href=""))
    return dict(story, subtasks=subtasks + [lines[row["key"]] for row in others])


def group(ident: str, title: str, note: str, units: list, lines: dict, fold: bool) -> dict:
    """{"id" (a fold's, kept open across reloads by the tab), "title", "note", "rows" (ordered() story_line()s),
    "fold" (closed until you open it)}."""
    return {"id": ident, "title": title, "note": note,
            "rows": ordered([story_line(unit, lines) for unit in units]), "fold": fold}


def split(units: list, lines: dict) -> tuple:
    """(the units not done, the Done ones), by anchor() and over(), each in their order."""
    ends = [over(anchor(one), lines) for one in units]
    return [one for one, end in zip(units, ends) if not end], [one for one, end in zip(units, ends) if end]


def done_fold(key: str, units: list, lines: dict) -> list:
    """The Done tickets of a group in a fold under it, "Done · 33", its count the rows it shows; none without any."""
    return [group(key, "Done", str(len(units)), units, lines, True)] if units else []


def sprinted(kind: str, sprint: dict, units: list, lines: dict, now: datetime) -> list:
    """A sprint's groups (SPRINTS): an active one open, its stories too, its Done tickets in a fold under it; another
    one folded."""
    shape, key = SPRINTS[kind], ident(sprint)
    left, done = split(units, lines) if shape["done"] else (units, [])
    count = counted(left, lines, kind in DONE_PLACES)
    return [group(f"{kind}:{key}", sprint.get("name") or "", dated(kind, sprint, count, now), left, lines,
                  shape["fold"])] + done_fold(f"done:{key}", done, lines)


def plain(units: list, lines: dict) -> list:
    """Without a sprint field: the tickets not done in one list with no heading, then the Done ones folded."""
    left, done = split(units, lines)
    return ([group("open", "", "", left, lines, False)] if left else []) + done_fold("done", done, lines)


def groups(units: list, read: dict, lines: dict, now: datetime) -> list:
    """The tab's groups, top to bottom (KINDS; group()'s), empty ones left out. units: family.units() of the read."""
    if not read.get("sprints"):
        return plain(units, lines)
    found = {kind: {} for kind in KINDS}                  # {kind: {its sprint's id: (sprint, [units])}}
    for unit in units:
        kind, sprint = where(anchor(unit), began(unit, lines))
        found[kind].setdefault(ident(sprint) if sprint else None, (sprint, []))[1].append(unit)
    shown = []
    for kind in KINDS:
        if kind in NAMED:
            title, fold = NAMED[kind]
            shown += [group(kind, title, str(counted(held, lines, kind in DONE_PLACES)), held, lines, fold)
                      for _, held in found[kind].values()]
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


def last_read(read: dict, login: bool, now: datetime) -> str:
    """The read time on the title's line, "" when the line under it says it (note())."""
    if not login or read.get("refused"):
        return ""
    if read.get("failedAt"):
        return "Jira did not answer " + clock.when(read["failedAt"], now)
    if read.get("at"):
        return "read from Jira " + clock.when(read["at"], now) if search.not_done(read.get("rows") or []) else ""
    return "Reading Jira…"


def note(read: dict, login: bool, now: datetime) -> str:
    """The line under the title, only with a button or as the answer: no login, a refused login, no open ticket."""
    if not login:
        return "Connect Jira to see your tickets."
    if read.get("refused"):
        return "Jira refused your login " + told(read["failedAt"], now)
    if read.get("at") and not read.get("failedAt") and not search.not_done(read.get("rows") or []):
        return "No open ticket of yours, from Jira " + told(read["at"], now)
    return ""


def said_held(read: dict, units: list, lines: dict, sorting: dict) -> None:
    """Each unit that starts nothing says why (family.held(), HELD) where nothing else is said: on its story's row, or,
    for someone else's story, on your subtasks of it not done. A story with no subtask of yours, while one waits to be
    sorted (triage.py), says that instead."""
    stopped = family.held(read)
    for head, yours, others in units:
        why = stopped.get(head["key"])
        if why == family.NONE_OF_YOURS and any(sorting.get(one["key"]) == triage.SORTING for one in others):
            why = triage.SORTING
        for one in (search.not_done(yours) if family.whose(read, head) else [head]) if why else []:
            if not lines[one["key"]]["now"]:
                lines[one["key"]]["now"] = dict(HELD, text=why)


def view(read: dict, login: bool, on: dict, now: datetime, mine: dict | None = None, menus: dict | None = None,
         heads: dict | None = None, jira: dict | None = None, sorting: dict | None = None) -> dict:
    """The tab's answer: {"login", "lastRead" (last_read()), "note", "stale" (the rows are an older read's), "refused", "count" (the tickets not
    done), "points" (the column shows), "groups" (groups())}. read: the kept read of the config's site ({} for none);
    on: who is on each ticket, who.facts()' {key: {kind: what}}; mine: {key: own.line()} of the tickets PR Watch's
    sessions are on; menus: {key: its row's menu} (mysession.menus()); heads: {story: its Start or Resume or None}
    (storystart.buttons()); jira: {key: its Jira moves' words} (move.said()); sorting: {subtask: its words} of the
    subtasks of yours-to-be (triage.words())."""
    read, mine, menus, heads, jira, sorting = ((read, mine or {}, menus or {}, heads or {}, jira or {}, sorting or {})
                                               if login else ({}, {}, {}, {}, {}, {}))
    heads = {**heads, **dict.fromkeys(family.held(read))}   # a unit that starts nothing has no Start
    rows, units = read.get("rows") or [], family.units(read)
    lines = {one["key"]: line(one, who.first(on, one["key"], search.story(one)), now, mine.get(one["key"]),
                              menus.get(one["key"]), heads, jira.get(one["key"])) for one in rows}
    for head, _, others in units:                         # the rows someone else's: a story, its other subtasks
        lines.update({one["key"]: theirs(one, mine.get(one["key"]), menus.get(one["key"]), heads, jira.get(one["key"]),
                                      sorting.get(one["key"], ""))
                      for one in [head, *others] if one["key"] not in lines})
    said_held(read, units, lines, sorting)
    return {"login": login, "lastRead": last_read(read, login, now), "note": note(read, login, now), "stale": bool(read.get("failedAt") and rows),
            "refused": bool(read.get("refused")), "count": len(search.not_done(rows)),
            "points": bool(read.get("points")), "groups": groups(units, read, lines, now)}
