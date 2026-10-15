"""Start and Build it on My tickets: PR Watch's own session on a ticket (skills/pr-implement), one per story.

Start, on a To Do ticket nobody is on: it looks again at the ticket's branches on origin (branches.one()), then asks
who.py; anyone on it, no start, and the row says who. Else it picks the repo (pick.py), keeps the story's start
(starts.py: "starting") and has the dashboard launch the session (`acts.launch`: bin/ticketstart.py makes a worktree
of PR Watch's own clone and starts Claude Code there, with the guard). One that could not start, or whose session
ended, has Start or Resume: the same start, in the repo it had, its own branch and PR left out of who is on it. A
move to the repo your user named that could not start is a Resume there too (moving()).
Build it, on a plan that is ready: the session is told (`acts.tell`, through the messenger), then the ticket moves
from To Do to In Progress (move.py), the one Jira write. Each act is one line in actions.log. My tickets' flow starts
and builds by itself the same way (autoplan.py: auto "plan"; autobuild.py: its own Build it).

A story's other subtask, while its session holds the story (starts.holds()), waits: Start keeps it in the record's
"waiting", after the same checks, and its row says "Waits for ABC-11's PR"; subtasks.py starts the next once that PR is
over. The tab's Start is a story's (storystart.py): it calls start() on each of its To Do subtasks of yours. A session
that ended, or a start that never finished, is found as the tab draws and after each check (sweep()): its row has
Resume."""
from __future__ import annotations

import os
import sys
from datetime import timedelta
from typing import Callable, Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import branches, clonefiles, move, pick, read, search, starts, view, who, work  # noqa: E402

STARTING = timedelta(minutes=20)                       # a start not done by then is over (its process died)
SOURCE = branches.SOURCE                               # the Errors panel's source: a Build it held for approval
OWN = ("pr", "branch")                                 # what its own session left: no one else on the ticket
TOLD, HELD = ("sent", "held"), "held"                 # the messenger's: a message that went; one held for approval
BUILDING = ("build", "test", "pr")                     # the steps of a session that builds
BUILD_NOW = ("Build it now by the pr-implement skill: your branch, the change, a test per criterion, the tests, the "
             "draft PR. PR Watch moves the ticket to In Progress itself.")   # the flow's Build says it too
BUILD_IT = "PR Watch: Build it. Your user said yes to your plan of {key}. " + BUILD_NOW
BY_PLAN = "plan"                                       # a start's "auto" when My tickets' Plan made it (autoplan.py)
STARTED = {"": "Start", BY_PLAN: "Plan by itself"}     # a start's "auto" (none: your Start), in actions.log


class Acts(Protocol):
    """What the dashboard does for a start, outside this plugin (bin/ticketstart.py)."""

    def launch(self, config: dict, story: str) -> None:
        """The story's start, in a process of its own: its worktree, its window, its session."""
        ...

    def tell(self, config: dict, record: dict, text: str) -> tuple:
        """(status, notice) of a message to the record's session (core/messenger.py's)."""
        ...

    def ended(self, config: dict, record: dict) -> str:
        """How the record's session ended, "" while it runs; its window closes once said."""
        ...

    def close(self, config: dict, record: dict, why: str) -> None:
        """The record's session ends, `why` its end: the story's next subtask takes its worktree."""
        ...

    def mine(self, config: dict, key: str, repo: str, name: str, prompt: str) -> dict:
        """Start in my session (mysession.py): your own session on ticket `key`, in your folder of `repo`, named
        `name`, `prompt` its first prompt: {"session", "name", "tmux", "where"}. Raises with why, in the row's words."""
        ...

    def runs(self, record: dict) -> bool:
        """True while the session Start in my session opened (mysession.kept()'s record) still runs."""
        ...

    def prompted(self, record: dict) -> bool:
        """True while Claude Code's list shows the record's session waiting on a prompt in its window (own.lines())."""
        ...


def no(text: str) -> dict:
    return {"ok": False, "message": text}


def config_of(host: Host, state_dir: str) -> dict:
    return dict(host.config(), state_dir=state_dir)


def row_of(state_dir: str, key: str) -> tuple:
    """(the ticket's row of the kept read, None for one not there or Done: nothing acts on it; every row)."""
    rows = read.kept(state_dir).get("rows") or []
    return next((one for one in search.not_done(rows) if one.get("key") == key), None), rows


def missing(key: str, rows: list) -> str:
    """Why ticket `key` has no row to act on (row_of()), in the row's words."""
    done = any(one.get("key") == key and search.done(one) for one in rows)
    return f"{key} is done" if done else f"{key} is not among your tickets"


def sprint_of(row: dict) -> dict:
    """{"sprint": its name} for a ticket in an active sprint, else {}: the start keeps it (left.py)."""
    sprint = row.get("sprint") or {}
    return {"sprint": sprint["name"]} if sprint.get("state") == "active" and sprint.get("name") else {}


def nobody_on(host: Host, config: dict, state_dir: str, found: dict, key: str, row: dict, skip: tuple = ()) -> str:
    """"" when nobody is on ticket `key` after a fresh look at its branches (kept in `found`, who.facts()'), else who,
    in the row's words."""
    fresh = branches.one(host, config, state_dir, key)
    if fresh:                                             # what the look found counts, kept or not
        found.setdefault(key, {})["branch"] = fresh
    on_it = view.now_line(who.first(found, key, search.story(row), skip=skip), host.clock())
    return on_it["text"] if on_it else ""


def moving(record: dict) -> bool:
    """True for a start that moved the session to the repo your user named (repomove.py) and failed: Start takes it
    up again as a Resume, in that repo, its old session still to end ("from")."""
    return record.get("state") == "failed" and bool(record.get("from"))


def end_moved(config: dict, acts: Acts, record: dict, why: str) -> None:
    """A move's old session ends, `why` its end, when the start that moves it ends first (Stop, or it never finished):
    its window is only in the record's "from"."""
    if record.get("from"):
        acts.close(config, record["from"], why)


def start(host: Host, state_dir: str, on: Callable[[dict], dict], acts: Acts, key: str, auto: str = "") -> tuple:
    """Start (or Resume) on ticket `key`: (200, {"ok": True}) once its start is kept and launched, else (4xx,
    {"ok": False, "message": why, in the row's words}). auto: "plan" when My tickets' flow starts it by itself (a key
    of STARTED; its record keeps it, for the session's first prompt), "" for your Start."""
    config, now = config_of(host, state_dir), host.clock()
    row, rows = row_of(state_dir, key)
    if not read.signed(host, config) or not row:
        return 404, no(missing(key, rows))
    story = search.story(row) or key
    held = starts.kept(state_dir).get(story) or {}
    if held.get("state") in starts.RUNNING and held.get("key") == key:
        return 409, no(f"PR Watch's session is on {story} already")
    waits = held.get("key") not in (None, key) and starts.holds(held, work.record(state_dir, held["key"]))
    if waits and key in (held.get("waiting") or []):
        return 409, no(f"{key} waits for {held['key']}'s PR already")
    again = held.get("key") == key and (held.get("state") == "ended" or moving(held))   # Resume: its own session ran
    if not again and row.get("category") != search.TODO:
        return 409, no(f"{key} is not in To Do: it is {row.get('status') or 'started'}")
    found = who.facts(state_dir, on(config))
    on_it = nobody_on(host, config, state_dir, found, key, row, skip=OWN if again else ())
    if on_it:
        return 409, no(on_it)
    if waits:
        return wait(host, state_dir, story, held, key, auto)
    watched = [repo["name"] for repo in config.get("repos") or []]
    try:
        repo, why = (held["repo"], held.get("why") or "") if again and held.get("repo") in watched else \
            pick.pick(watched, row, rows, found, clonefiles.lister(state_dir))
    except ValueError as failure:
        return 409, no(str(failure))
    told = {name: held[name] for name in ("build", "moved", "from") if again and name in held}   # Build it said
                                                          # before; a move's old session, its start not done
    waiting = [other for other in held.get("waiting") or [] if other != key]   # the story's others wait on
    planned = [other for other in held.get("byPlan") or [] if other in waiting]   # those Plan put there
    failed_plan = held.get("key") == key and held.get("state") == "failed" and held.get("auto") == BY_PLAN
    mark = auto or (BY_PLAN if failed_plan else "")   # your Start on a failed Plan start keeps Plan's hold
    after = {"after": held["key"]} if held.get("key") not in (None, key) else {}   # its worktree held another's work
    record = {"key": key, "title": row.get("title") or "", "repo": repo, "why": why, "state": "starting",
              "at": now.strftime(clock.STAMP), **sprint_of(row), **told, **after,
              **({"waiting": waiting} if waiting else {}), **({"byPlan": planned} if planned else {}),
              **({"auto": mark} if mark else {})}
    if not starts.claim(state_dir, story, record):
        return 409, no(f"PR Watch's session is on {story} already")
    os.makedirs(work.folder(state_dir, key), exist_ok=True)
    acts.launch(config, story)
    host.log(state_dir, f"{key}: {'Resume' if again else STARTED[auto]} on My tickets: PR Watch starts its session "
                        f"in {repo} ({why})")
    return 200, {"ok": True}


def wait(host: Host, state_dir: str, story: str, held: dict, key: str, auto: str = "") -> tuple:
    """Ticket `key` waits for the story's session, on `held`'s ticket until its PR is over: (200, {"ok": True}) once
    kept, (409, why) when the story changed meanwhile."""
    planned = {"byPlan": [*(held.get("byPlan") or []), key]} if auto else {}   # its next start says Plan made it
    if not starts.settle(state_dir, story, held, dict(held, waiting=[*(held.get("waiting") or []), key], **planned)):
        return 409, no(f"PR Watch's session on {story} changed meanwhile: press Start again")
    host.log(state_dir, f"{key}: {STARTED[auto]} on My tickets: it waits for {held['key']}'s PR; PR Watch's session "
                        f"on {story} takes it next")
    return 200, {"ok": True}


def build(host: Host, state_dir: str, acts: Acts, key: str, text: str = BUILD_IT, by: str = "Build it") -> tuple:
    """Build it on ticket `key`: kept first (a second press is refused), then its session told `text`, then the one
    Jira move; (200, {"ok": True, "moved": its words}), else (4xx, {"ok": False, "message": why}). A message the
    session holds for your approval moves nothing yet: the row says to approve it there, and sweep() moves the ticket
    once the session says it builds. by: who said it, in actions.log (the flow's Build: autobuild.py)."""
    config = config_of(host, state_dir)
    row, _ = row_of(state_dir, key)
    story, record = starts.of(state_dir, key, search.story(row) if row else None)
    if not record or record.get("state") != "started":
        return 409, no(f"PR Watch's session is not on {key}")
    if record.get("build") or work.record(state_dir, key).get("step") != "planned":
        return 409, no("Its plan is not waiting for Build it")
    pressed = dict(record, build=host.clock().strftime(clock.STAMP))
    if not starts.settle(state_dir, story, record, pressed):
        return 409, no("Build it was pressed already")
    try:
        status, notice = acts.tell(config, record, text.format(key=key))
    except Exception as failure:                          # the messenger broke: nothing was told
        status, notice = "failed", log.one_line(failure, 160)
    if status not in TOLD:
        starts.settle(state_dir, story, pressed, record)   # Build it again, once the session can hear it
        return 409, no(f"Its session did not get Build it: {notice}")
    if status == HELD:
        starts.settle(state_dir, story, pressed, dict(pressed, held=notice or "it waits for your approval"))
        host.log(state_dir, f"{key}: {by} on My tickets: its session holds it for your approval")
        host.report(SOURCE, "info", f"{key}: Build it waits for your approval in PR Watch's session",
                    fix_hint=f"Approve it in its window, {record.get('tmux')}, on PR Watch's tmux server. Claude Code "
                    "holds a message between sessions in different permission modes.", state_dir=state_dir,
                    group=f"build {key}")
        return 200, {"ok": True, "moved": ""}
    moved = move.to_in_progress(host, read.site_of(config), state_dir, key)
    starts.settle(state_dir, story, pressed, dict(pressed, moved=moved))
    host.log(state_dir, f"{key}: {by} on My tickets: its session was told; {moved}")
    return 200, {"ok": True, "moved": moved}


def sweep(host: Host, state_dir: str, acts: Acts) -> None:
    """Each session that ended is kept "ended" with how; each start not done STARTING after Start, "failed". One line
    in actions.log each. A Build it with no Jira move yet (held for your approval, or said before a Resume) makes its
    move once the session builds."""
    config, now = config_of(host, state_dir), host.clock()
    for story, record in starts.kept(state_dir).items():
        if record.get("build") and not record.get("moved") and \
                work.record(state_dir, record["key"]).get("step") in BUILDING:
            approved = dict(record, moved=move.to_in_progress(host, read.site_of(config), state_dir, record["key"]))
            approved.pop("held", None)
            if not starts.settle(state_dir, story, record, approved):
                continue                                  # changed meanwhile: the next sweep sees it
            record = approved
        if record.get("state") == "started":
            how = acts.ended(config, record)
            change = {"state": "ended", "error": how} if how else None
        elif record.get("state") == "starting" and now >= clock.parse_stamp(record["at"]) + STARTING:
            change = {"state": "failed", "error": "its start did not finish"}
        else:
            continue
        if change and starts.settle(state_dir, story, record, dict(record, **change, at=now.strftime(clock.STAMP))):
            host.log(state_dir, f"{record.get('key')}: PR Watch's session on it {change['state']}: {change['error']}")
            if change["state"] == "failed":
                end_moved(config, acts, record, change["error"])
