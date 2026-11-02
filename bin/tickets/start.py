"""Start and Build it on My tickets: PR Watch's own session on a ticket (skills/pr-implement), one per story.

Start, on a To Do ticket nobody is on: it looks again at the ticket's branches on origin (branches.one()), then asks
who.py; anyone on it, no start, and the row says who. Else it picks the repo (pick.py), keeps the story's start
(starts.py: "starting") and has the dashboard launch the session (`acts.launch`: bin/ticketstart.py makes a worktree
of PR Watch's own clone and starts Claude Code there, with the guard). One that could not start, or whose session
ended, has Start or Resume: the same start, in the repo it had, its own branch and PR left out of who is on it. A
move to the repo your user named that could not start is a Resume there too (moving()).
Build it, on a plan that is ready: the session is told (`acts.tell`, through the messenger), or, when Settings'
building row names another model than it runs on, its window starts again in the same conversation with the word as
its first message (`acts.switch`); the Jira moves are move.py's. Each act is
one line in actions.log. My tickets' flow starts and builds by itself the same way (autoplan.py: auto "plan";
autobuild.py: its own Build it).

A ticket whose plan names another watched repo gets a session there too, a part (parts.py): Build it tells it, Stop
ends it (stop.py), sweep() sees its end.
A story's other subtask, while its session holds the story (starts.holds()), waits: Start keeps it in the record's
"waiting", after the same checks, and its row says "Waits for ABC-11's PR"; subtasks.py starts the next once that PR is
open. The tab's Start is a story's (storystart.py): it calls start() on each of its To Do subtasks of yours. A session
that ended, or a start that never finished, is found as the tab draws and after each check (sweep()): its row has
Resume; one whose window ended by itself ("crashed") is resumed once by Plan (autoplan.py)."""
from __future__ import annotations

import os
import sys
from datetime import timedelta
from typing import Callable, Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, log, usagewait  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import (automode, branches, clonefiles, door, flow, pick, read, repoclues, search, situation,  # noqa: E402
                     sprintmove, settle, stalled, startlog, starts, states, storywork, view, who, work)

STARTING = timedelta(minutes=20)                       # a start not done by then is over (its process died)
SOURCE = branches.SOURCE                               # the Errors panel's source: a Build it held for approval
OWN = ("pr", "branch")                                 # what its own session left: no one else on the ticket
TOLD, HELD = ("sent", "held"), "held"                 # the messenger's: a message that went; one held for approval
BUILD_NOW = ("Build it now by the pr-implement skill: your branch, the change, a test per criterion, the tests, the "
             "PR, ready for review (never --draft).")  # the flow's Build says it too
BUILD_IT = "PR Watch: Build it. Your user said yes to your plan of {key}. " + BUILD_NOW
STORY_CHOICE = ("full", "prs")                         # the record's fields that belong to the story: its next subtask keeps them
BY_PLAN = "plan"                                       # a start's "auto" when My tickets' Plan made it (autoplan.py)
FINISH = "finish"                                      # a start's "auto" when a merge restarts a session
STARTED = {"": "Start", BY_PLAN: "Plan by itself",     # a start's "auto" (none: your Start), in actions.log
           FINISH: "Finish after the merge"}


class Acts(Protocol):
    """What the dashboard does for a start, outside this plugin (bin/ticketstart.py)."""

    def launch(self, config: dict, story: str) -> None:
        """The story's start, in a process of its own: its worktree, its window, its session."""
        ...

    def tell(self, config: dict, record: dict, text: str, once: str = "") -> tuple:
        """(status, notice) of a message to the record's session (core/messenger.py's). `once`: a mark the message
        carries; the session's log holding it means it got it (your answer: sent so it arrives, once)."""
        ...

    def switch(self, config: dict, record: dict, text: str, story: str) -> dict | None:
        """Where Settings' building row names another model or effort than the record's session runs on: its window
        starts again in the same conversation on that row's, `text` its first message; the record's new {kind, model,
        effort}. None when it runs on that row's already (nothing restarts; tell() it). Raises with why when it
        cannot start again."""
        ...

    def automatic(self, config: dict, keys: list, on: bool) -> None:
        """Auto-fix and Auto-push of the open PRs `keys` ("<repo>#<PR>") set to `on`: the card's Fully automatic switch
        (autoswitch.py)."""
        ...

    def ended(self, config: dict, record: dict) -> str:
        """How the record's session ended, "" while it runs; its window closes once said."""
        ...

    def process(self, config: dict, record: dict) -> bool | None:
        """True while the record's session has a live process (bin/health: sessions()), False when it has none, None
        when Claude Code's list cannot be read."""
        ...

    def close(self, config: dict, record: dict, why: str) -> None:
        """The record's session ends, `why` its end: the story's next subtask takes its place, in its own worktree."""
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

    def dialog(self, record: dict) -> dict | None:
        """Claude Code's own question dialog open in the record's session's window, from its transcript (dialog.py's
        open_in()), or None."""
        ...

    def live(self, state_dir: str, record: dict, stage: str | None = None) -> dict | None:
        """The {text, title} line of the record's session while it runs (bin/sessionlive.py: of()), else None.
        stage: "Planning" or "Building", the step it is at (own.stage())."""
        ...

    def press(self, record: dict, keys: list) -> bool:
        """Keys pressed in the record's session's window, one after another ("Down", "Enter"); True when it took
        them."""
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


def start(host: Host, state_dir: str, on: Callable[[dict], dict], acts: Acts, key: str, auto: str = "",
          full: bool | None = None) -> tuple:
    """Start (or Resume) on ticket `key`: (200, {"ok": True}) once its start is kept and launched, else (4xx,
    {"ok": False, "message": why, in the row's words}). auto: "plan" when My tickets' flow starts it by itself (a key
    of STARTED; its record keeps it, for the session's first prompt), "" for your Start. full: the dialog's Fully
    automatic pick (automode.py); None keeps the record's own choice, else the ticket follows the switch. Your Start
    is one move of the session to "starting" through the table first (door.click(); the page's version is checked by
    storystart.start()): a session that starts or runs is refused with its line, and a move the rest of the start
    then refuses, or that raises, is taken back (door.undo())."""
    config, now = config_of(host, state_dir), host.clock()
    row, rows = row_of(state_dir, key)
    if not read.signed(host, config) or not row:
        return 404, no(missing(key, rows))
    story = search.story(row) or key
    held = settle.settle(host, state_dir, config, acts, story, starts.kept(state_dir).get(story) or {})
    waits = held.get("key") not in (None, key) and starts.holds(held, work.record(state_dir, held["key"]))
    moved = None
    if not auto and not waits:
        moved = door.click(state_dir, key, states.SESSION, "starting", None, "Start")
        if moved["refused"]:
            return 409, no(moved["line"])
    try:
        status, said = begin(host, state_dir, on, acts, key, auto, full, (config, now, row, rows, story, held, waits))
    except Exception:
        if moved:
            door.undo(state_dir, key, states.SESSION, moved, "its start broke")
        raise
    if moved and status != 200:
        door.undo(state_dir, key, states.SESSION, moved, said["message"])
    return status, said


def begin(host: Host, state_dir: str, on: Callable[[dict], dict], acts: Acts, key: str, auto: str, full: bool | None,
          seen: tuple) -> tuple:
    """The rest of start(): its checks, the repo, the record kept and the session launched. `seen`: start()'s
    (config, now, row, rows, story, held, waits)."""
    config, now, row, rows, story, held, waits = seen
    if held.get("state") in starts.RUNNING and held.get("key") == key:
        return 409, no(f"PR Watch's session is on {story} already")
    if waits and key in (held.get("waiting") or []):
        return 409, no(f"{key} waits for {held['key']}'s PR already")
    again = held.get("key") == key and (held.get("state") == "ended" or moving(held))   # Resume: its own session ran
    parked = stalled.stalled(state_dir, key, held)         # left at its plan, no session: started already
    if not (again or parked) and row.get("category") != search.TODO:
        return 409, no(f"{key} is not in To Do: it is {row.get('status') or 'started'}")
    found = who.facts(state_dir, on(config))
    on_it = nobody_on(host, config, state_dir, found, key, row, skip=OWN if again or parked else ())
    if on_it:
        return 409, no(on_it)
    if not (again or parked):
        sprintmove.attempt(host, config, state_dir, row, rows)
    if waits:
        return wait(host, state_dir, story, held, key, auto)
    watched = [repo["name"] for repo in config.get("repos") or []]
    try:
        repo, why = (held["repo"], held.get("why") or "") if again and held.get("repo") in watched else \
            pick.pick(watched, row, rows, found, clonefiles.lister(state_dir), pick.full_names(config),
                      repoclues.merged(host, config), repoclues.holds(host, config))
    except ValueError as failure:
        return 409, no(str(failure))
    # Build it said before, the Jira move made (a Resume makes none again), Plan's one resume; a move's old session,
    # its start not done; the subtask before, its own worktree and its PR's branch
    told = {name: held[name] for name in ("build", "builtFor", "moved", "from", "after", "afterPr", "autoResumed")
            if again and name in held}
    story_prs = {"prs": held["prs"]} if held.get("prs") else {}   # the story's PRs seen, whichever subtask starts
    waiting = [other for other in held.get("waiting") or [] if other != key]   # the story's others wait on
    planned = [other for other in held.get("byPlan") or [] if other in waiting]   # those Plan put there
    failed_plan = held.get("key") == key and held.get("state") == "failed" and held.get("auto") == BY_PLAN
    mark = auto or (BY_PLAN if failed_plan else "")   # your Start on a failed Plan start keeps Plan's hold
    after = {"after": held["key"]} if held.get("key") not in (None, key) else {}   # its worktree held another's work
    record = {"key": key, "title": row.get("title") or "", "repo": repo, "why": why, "state": "starting",
              "at": now.strftime(clock.STAMP), **sprint_of(row), **told, **story_prs, **after,
              **({"waiting": waiting} if waiting else {}), **({"byPlan": planned} if planned else {}),
              **({"auto": mark} if mark else {}),
              **automode.kept_choice(full, held, flow.on(config, flow.FULL))}
    if not starts.claim(state_dir, story, record):
        return 409, no(f"PR Watch's session is on {story} already")
    os.makedirs(work.folder(state_dir, key), exist_ok=True)
    acts.launch(config, story)
    how = STARTED[auto] if auto == FINISH else 'Resume by itself' if again and auto else 'Resume' if again \
        else STARTED[auto]
    host.log(state_dir, f"{key}: {how} on My tickets: PR Watch starts its session in {repo} ({why})")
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


def say(config: dict, acts: Acts, story: str, record: dict, text: str) -> tuple:
    """Build it's word to the session: (status, notice, the record's new model fields). A building row that names
    another model starts its window again with the word as its first message (acts.switch()); else it is told."""
    moved = acts.switch(config, record, text, story)
    if moved is None:
        return (*acts.tell(config, record, text), {})
    return TOLD[0], "", moved


def build(host: Host, state_dir: str, acts: Acts, key: str, text: str = BUILD_IT, by: str = "Build it",
          version: object = None, clicked: bool = False) -> tuple:
    """Build it on ticket `key`: kept first (a second press is refused), then its session told `text`; (200, {"ok":
    True}), else (4xx, {"ok": False, "message": why}). A message the session holds for your approval: the row says to
    approve it there. No Jira move: the start's is move.py's. by: who said it, in actions.log (the flow's
    Build: autobuild.py). clicked: your press on My tickets (`version` the page read): the plan's step moves from Plan
    ready to Building through the table first (door.click()), a step with no such row is refused with its line, and
    the move is taken back when the session did not get it (door.undo())."""
    config = config_of(host, state_dir)
    row, _ = row_of(state_dir, key)
    story, record = starts.of(state_dir, key, search.story(row) if row else None)
    if not record or record.get("state") != "started":
        return 409, no(f"PR Watch's session is not on {key}")
    said = storywork.said(state_dir, story, record)        # a story built as itself: its subtask's plan, too
    moved = door.click(state_dir, said["on"], states.STEP, "build", version, "Build it", key) if clicked else None
    if moved and moved["refused"]:
        return 409, no(moved["line"])
    try:
        status, answer = tell_build(host, config, state_dir, acts, key, text, by, (story, record, said))
    except Exception:
        if moved:
            door.undo(state_dir, said["on"], states.STEP, moved, "Build it broke")
        raise
    if moved and status != 200:
        door.undo(state_dir, said["on"], states.STEP, moved, answer["message"])
    return status, answer


def tell_build(host: Host, config: dict, state_dir: str, acts: Acts, key: str, text: str, by: str,
               seen: tuple) -> tuple:
    """The rest of build(): the plan waits, the limit holds, the press kept and the session told. `seen`: build()'s
    (story, record, said)."""
    story, record, said = seen
    if not situation.plan_waits(record, said):
        return 409, no("Its plan is not waiting for Build it")
    waits = host.held(config, usagewait.BUILDING, host.clock())    # a limit of the Usage tab: Build it waits for it too
    if waits:
        return 409, no(usagewait.says(waits, host.clock()))
    built = {"builtFor": said["on"]} if said["on"] != key else {}   # a subtask's plan: its key
    pressed = dict({name: value for name, value in record.items() if name not in ("held", "builtFor")},
                   build=host.clock().strftime(clock.STAMP), **built)   # a hold or a subtask of the plan before go
    if not starts.settle(state_dir, story, record, pressed):
        return 409, no("Build it was pressed already")
    try:
        status, notice, moved = say(config, acts, story, record, text.format(key=said["on"]))
    except Exception as failure:                          # the window or the messenger broke: nothing was told
        status, notice, moved = "failed", log.one_line(failure, 160), {}
    if moved and starts.settle(state_dir, story, pressed, dict(pressed, **moved)):
        pressed = dict(pressed, **moved)                  # its row says what it runs on now
    if status not in TOLD:
        starts.settle(state_dir, story, pressed, record)   # Build it again, once the session can hear it
        return 409, no(f"Its session did not get Build it: {notice}")
    if status == HELD:
        starts.settle(state_dir, story, pressed, dict(pressed, held=notice or "it waits for your approval"))
        host.log(state_dir, f"{key}: {by} on My tickets: its session holds it for your approval")
        build_parts(host, config, state_dir, acts, story, text.format(key=said["on"]))
        host.report(SOURCE, "info", f"{key}: Build it waits for your approval in PR Watch's session",
                    fix_hint=f"Approve it in its window, {record.get('tmux')}, on PR Watch's tmux server. Claude Code "
                    "holds a message between sessions in different permission modes.", state_dir=state_dir,
                    group=f"build {key}")
        return 200, {"ok": True}
    host.log(state_dir, f"{key}: {by} on My tickets: its session was told")
    build_parts(host, config, state_dir, acts, story, text.format(key=said["on"]))
    return 200, {"ok": True}


def build_parts(host: Host, config: dict, state_dir: str, acts: Acts, story: str, text: str) -> None:
    """Build it on the story is Build it on each of its parts (parts.py), at the press and at each check after:
    each that runs and was not told is told `text`; one still starting is told at a check once it runs. One line
    each."""
    at = host.clock().strftime(clock.STAMP)
    for repo, part in starts.parts(state_dir, story).items():
        if part.get("state") != "started" or part.get("build"):
            continue
        pressed, unit = dict(part, build=at), starts.unit(story, repo)
        if not starts.settle(state_dir, unit, part, pressed):
            continue
        try:
            status, notice, moved = say(config, acts, story, part, text)
        except Exception as failure:                      # the window or the messenger broke: nothing was told
            status, notice, moved = "failed", log.one_line(failure, 160), {}
        if status not in TOLD:                            # tried again at the next check; one line per new why
            starts.settle(state_dir, unit, pressed, dict(part, buildFailed=notice))
            if part.get("buildFailed") != notice:
                host.log(state_dir, f"{part['key']}: its session in {repo} did not get Build it: {notice}")
            continue
        if moved:
            starts.settle(state_dir, unit, pressed, dict(pressed, **moved))
        host.log(state_dir, f"{part['key']}: Build it: its session in {repo} " + ("holds it for your approval"
                                                                                  if status == HELD else "was told"))


def sweep(host: Host, state_dir: str, acts: Acts) -> None:
    """Each session whose window ended is kept "ended" and "crashed" (no Stop or merge settled it first: stop.py,
    mergedend.py and subtasks.py settle the record before they close the window) with how; each start not done
    STARTING after Start, "failed". One line in actions.log each."""
    config, now = config_of(host, state_dir), host.clock()
    for story, record in starts.every(state_dir).items():   # a part's too (parts.py)
        if record.get("state") == "started":
            change = settle.change(host, acts, config, record) or None
        elif record.get("state") == "starting":
            died = startlog.stopped(state_dir, record["key"])   # its process is gone: no waiting out STARTING
            if not died and now < clock.parse_stamp(record["at"]) + STARTING:
                continue
            change = {"state": "failed", "error": died or "its start did not finish"}
        else:
            continue
        if change and starts.settle(state_dir, story, record, dict(record, **change, at=now.strftime(clock.STAMP))):
            host.log(state_dir, f"{record.get('key')}: PR Watch's session on it {change['state']}: {change['error']}")
            if change["state"] == "failed":
                end_moved(config, acts, record, change["error"])
