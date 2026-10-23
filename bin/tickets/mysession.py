"""Start in my session: a skill you pick in Settings › Tickets (for the maintainer, ticket-workflow) gives each
ticket's row the menu item "Start in my session": a story's, never its subtasks' (the session works on the story,
yours or someone else's, and its repo is picked by its subtasks). It opens your own Claude session on the ticket, in
your folder of the repo, with "Use the <skill> skill: let's work on <KEY>": your settings and your permissions, no
guard. You drive
it; PR Watch only launches it (`acts.mine`: bin/ticketmine.py) and keeps off the ticket. A claim first (claims.py, by
BY), so its own session never starts there; once Claude Code lists your session, the row says "Your session is on
it". While its window runs (`acts.runs`), the row's menu has Open terminal instead, whatever the session calls itself
by then. The claim stays after it ends, as every claim, until you let it go (`pr-watch-ctl.sh unclaim-ticket`); one
the press made goes again when the session does not open.

The skill is kept in <state_dir>/instructions/mine.json, {"skill"}, beside your instructions; each change is a line
in settings.log. Each session opened is kept in <state_dir>/tickets/mysessions.json, written whole under its lock:
{KEY: {"session", "name", "tmux", "where", "repo", "skill", "at"}}, the last one per ticket."""
from __future__ import annotations

import os
import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import (claims, clonefiles, family, fields, instructions, pick, read, repoclues, search,  # noqa: E402
                     start as starting, starts, who)

CHOICE, OPENED = "mine.json", "mysessions.json"        # the skill (instructions folder); the sessions (tickets folder)
BY = "Start in my session"                             # its claim's "by": the row's hover says it
PRESS, TERM = "mine", "term"                           # the menu's acts: POST /api/tickets/mine; Open terminal
PROMPT = "Use the {skill} skill: let's work on {key}"   # your session's first prompt
NAME = "{key} · {skill}"                               # its name: the key in it, so the row finds it as yours
PICK_FIRST = "Pick your skill first: Settings › Tickets › Start in my session"


def choice_path(state_dir: str) -> str:
    return os.path.join(instructions.folder(state_dir), CHOICE)


def opened_path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, OPENED)


def skill(state_dir: str) -> str:
    """The skill picked, "" for none."""
    return str(files.read_json(choice_path(state_dir)).get("skill") or "")


def shown(state_dir: str, at: str | None = None) -> dict:
    """Settings' row: {"skill", "gone": its words when it is no longer installed, else ""}."""
    picked = skill(state_dir)
    return {"skill": picked, "gone": instructions.gone(state_dir, {"kind": "skill", "value": picked}, at) if picked
            else ""}


def choose(state_dir: str, asked: dict, repos: object = (), at: str | None = None) -> tuple:
    """Settings' pick ({"skill"}, "" for none): (200, {"ok": True}), or (400, {"ok": False, "message"}) for a skill
    that is not installed. A line in settings.log."""
    picked = str(asked.get("skill") or "").strip()
    if picked and picked not in instructions.skills(at):
        return 400, {"ok": False, "message": f"No installed skill named {picked}"}
    os.makedirs(instructions.folder(state_dir), exist_ok=True)
    with files.locked(choice_path(state_dir)):
        if skill(state_dir) == picked:
            return 200, {"ok": True}
        files.write_json(choice_path(state_dir), {"skill": picked})
    log.log_action(state_dir, f"config changed: Start in my session: {picked or 'none'}", log.SETTINGS_LOG)
    return 200, {"ok": True}


def kept(state_dir: str) -> dict:
    """{KEY: the session opened last on it}, {} before the first."""
    return files.read_tables(opened_path(state_dir))


def yours_on(found: dict, key: str, story: str | None) -> str:
    """The name of your session on the ticket or its story, as who.facts() has it; "" for none."""
    for one in (key, story):
        if one and "session" in (found.get(one) or {}):
            return found[one]["session"] or "a session of yours"
    return ""


def why_not(running: dict, found: dict, key: str, story: str | None) -> str:
    """"" when Start in my session may open your session on the ticket; else why not, in the row's words. running:
    starts.kept(), PR Watch's sessions by story."""
    if (running.get(story or key) or {}).get("state") in starts.RUNNING:
        return f"PR Watch's session is on {story or key}: Stop it on its card first"
    name = yours_on(found, key, story)
    return f"Your session is on it already: {name}" if name else ""


def menus(state_dir: str, rows: list, found: dict, runs: Callable[[dict], bool], at: str | None = None) -> dict:
    """{key: [{"label", "act"}]}: the menu of each row of `rows`, the stories and the tickets of their own
    (family.listed()), never a subtask's. Open terminal while the session Start in my session opened on it runs
    (runs(record): acts.runs); else, with a skill picked and installed, Start in my session where why_not() says
    nothing."""
    picked, opened, running, items = skill(state_dir), kept(state_dir), starts.kept(state_dir), {}
    ready = picked and not instructions.gone(state_dir, {"kind": "skill", "value": picked}, at)
    for row in search.not_done(rows):
        key, story = row["key"], search.story(row)
        if key in opened and runs(opened[key]):
            items[key] = [{"label": "Open terminal", "act": TERM}]
        elif ready and not why_not(running, found, key, story):
            items[key] = [{"label": BY, "act": PRESS}]
    return items


def start(host: Host, state_dir: str, on: Callable[[dict], dict], acts: starting.Acts, key: str) -> tuple:
    """Start in my session on ticket `key`: (200, {"ok": True}) once your session opened, else (4xx, {"ok": False,
    "message": why, in the row's words}). The claim comes first, so PR Watch starts nothing there meanwhile, then a
    second look at PR Watch's sessions (one may have started just before it); a claim it made goes again when the
    session does not open."""
    config: dict = dict(host.config(), state_dir=state_dir)
    now, picked = host.clock(), skill(state_dir)
    if not picked:
        return 409, {"ok": False, "message": PICK_FIRST}
    gone = instructions.gone(state_dir, {"kind": "skill", "value": picked})
    if gone:
        return 409, {"ok": False, "message": gone[0].upper() + gone[1:]}
    row, rows = starting.row_of(state_dir, key)
    head, left = family.of(read.kept(state_dir), key, family.listed)   # a story of your subtasks, whoever's
    row = row or head
    if not read.signed(host, config) or not row:
        return 404, {"ok": False, "message": starting.missing(key, rows)}
    story, found, record = search.story(row), who.facts(state_dir, on(config)), kept(state_dir).get(key)
    refused = "Your session on it runs already: Open terminal is in its row's menu" if record and acts.runs(record) \
        else why_not(starts.kept(state_dir), found, key, story)
    if refused:
        return 409, {"ok": False, "message": refused}
    held, watched = starts.kept(state_dir).get(story or key) or {}, [repo["name"] for repo in config.get("repos") or []]
    try:
        lead = left[0] if left else row                   # a story's repo: its subtasks' PRs and branches
        repo = held["repo"] if held.get("repo") in watched else \
            pick.pick(watched, lead, rows, found, clonefiles.lister(state_dir), pick.full_names(config),
                      repoclues.merged(host, config), repoclues.holds(host, config))[0]
    except ValueError as failure:
        return 409, {"ok": False, "message": str(failure)}
    claimed, _ = claims.claim(state_dir, key, BY, now)
    try:
        refused = why_not(starts.kept(state_dir), {}, key, story)   # Plan by itself, just before the claim
        if refused:
            raise ValueError(refused)
        opened = acts.mine(config, key, repo, NAME.format(key=key, skill=picked), PROMPT.format(skill=picked, key=key))
    except Exception as failure:                          # Refused, in the row's words; else what broke
        if claimed:
            claims.unclaim(state_dir, key)
        said = refused or f"Your session did not open: {log.one_line(failure, 160)}"
        return 409, {"ok": False, "message": said}
    files.put_key(opened_path(state_dir), key, dict(opened, repo=repo, skill=picked, at=now.strftime(clock.STAMP)))
    host.log(state_dir, f"{key}: Start in my session on My tickets: your session opened in {opened.get('where')} "
                        f"with the {picked} skill (tmux {opened.get('tmux')})")
    return 200, {"ok": True}
