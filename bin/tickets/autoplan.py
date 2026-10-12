"""Plan by itself, the first step of My tickets' flow (flow.PLAN): after each check, inside the working hours, PR Watch
starts its own session (start.start(), as Start does, so it plans and waits for Build it) on each To Do ticket of your
active sprints that nobody is on and no open "is blocked by" link holds. It goes in the order of the tab's rows: the
sprint that ends first first, then Jira's rank. It starts one while fewer than Sessions at once (flow.at_once()) of
its sessions plan or build (busy()). A session counts from its start until its draft PR (step "pr"), also while it
asks you or waits for Build it. The others wait, and their row says "Queued · 1st" (queued()).
What Plan leaves to you: a ticket PR Watch's session worked on before (its folder: it ended, failed or you stopped
it), yours to Resume; a subtask of a story whose session ended on another ticket still open (Resume that one first);
a story with subtasks among your tickets (Plan takes its subtasks). A subtask whose story PR Watch's session holds
waits for it, as after Start, and takes no session. A session Plan started that could not start holds Plan, as the
same cause would fail the next ones too: Plan tries that ticket again an hour later (RETRY), or at once on your
Start, and goes on once it starts, leaves your open tickets, or someone else is on it. A Jira read that failed
starts nothing: its rows may be old."""
from __future__ import annotations

import sys
from datetime import timedelta
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from core.words import ordinal  # noqa: E402
from tickets import flow, read, search, start, starts, who, work  # noqa: E402

AUTO = start.BY_PLAN                                   # its starts' "auto" (start.STARTED)
RETRY = timedelta(hours=1)                             # a start Plan made that failed: tried again after this
QUEUED = "PR Watch plans it when a session is free (Sessions at once: {most})"   # a queued row's hover
HELD = "Plan waits: the session on {key} could not start. It tries again in an hour; Start tries now"


def busy(state_dir: str) -> int:
    """How many of PR Watch's sessions on your tickets plan or build now: those that start or run, before their draft
    PR and not stopped before the push."""
    count = 0
    for record in starts.kept(state_dir).values():
        if record.get("key") and record.get("state") in starts.RUNNING:
            said = work.record(state_dir, record["key"])
            count += said.get("step") != work.PUSH and not said.get("stopped")
    return count


def failed(state_dir: str, kept: dict) -> tuple:
    """(story, record) of a session Plan started that could not start, on a ticket still among your open ones in the
    Jira read `kept`; ("", {}) for none."""
    keys = {row["key"] for row in search.not_done(kept.get("rows") or [])}
    return next(((story, record) for story, record in starts.kept(state_dir).items() if record.get("auto") == AUTO
                 and record.get("state") == "failed" and record.get("key") in keys), ("", {}))


def taken(state_dir: str, held: dict) -> set:
    """The keys Plan leaves alone: those PR Watch's session worked on or holds, and those waiting for a story's."""
    return work.worked(state_dir) | {record.get("key") for record in held.values()} | \
        {key for record in held.values() for key in record.get("waiting") or []}


def place(state_dir: str, row: dict, held: dict, open_keys: set) -> bool | None:
    """Whether the ticket waits for its story's session (True: it takes no session), or None when that story's
    session ended on another ticket that is still yours: Resume that one first."""
    holder, key = held.get(search.story(row) or row["key"]) or {}, row["key"]
    if holder.get("key") in (None, key):
        return False
    if starts.holds(holder, work.record(state_dir, holder["key"])):
        return True
    return None if holder["key"] in open_keys else False


def candidates(state_dir: str, kept: dict, found: dict) -> list:
    """[(key, waits)] of the tickets Plan may start, in the rows' order. kept: the Jira read (read.kept()); found:
    who.facts(). waits: a subtask whose story PR Watch's session holds on another ticket (it takes no session)."""
    rows, held = search.not_done(kept.get("rows") or []), starts.kept(state_dir)
    left, open_keys = taken(state_dir, held), {row["key"] for row in rows}
    stories = {search.story(row) for row in rows} - {None}
    listed = []
    for rank, row in enumerate(rows):
        sprint, key = row.get("sprint") or {}, row["key"]
        if sprint.get("state") != "active" or row.get("category") != search.TODO or row.get("blockedBy") \
                or key in left or key in stories or who.first(found, key, search.story(row)):
            continue
        waits = place(state_dir, row, held, open_keys)
        if waits is not None:
            listed.append((search.soonest(sprint, "end"), rank, key, waits))
    return [(key, waits) for _, _, key, waits in sorted(listed)]


def usable(config: dict, kept: dict) -> bool:
    """True when Plan is on and the Jira read is the config's site's and worked last time."""
    return flow.on(config, flow.PLAN) and kept.get("site") == read.site_of(config) and not kept.get("failedAt")


def queued(config: dict, state_dir: str, kept: dict, found: dict) -> dict:
    """{key: its row's words} of the tickets Plan starts next, while it is on: "Queued · 1st", "Queued · 2nd" and on,
    dim, with no Start. kept, found: as candidates()'."""
    if not usable(config, kept):
        return {}
    _, stuck = failed(state_dir, kept)
    title = HELD.format(key=stuck["key"]) if stuck else QUEUED.format(most=flow.at_once(config))
    lined = [key for key, waits in candidates(state_dir, kept, found) if not waits]
    return {key: {"kind": "queued", "tone": "", "text": f"Queued · {ordinal(at)}", "title": title}
            for at, key in enumerate(lined, 1)}


def plan(host: Host, state_dir: str, on: Callable[[dict], dict], acts: start.Acts, working: bool) -> None:
    """Plan's turn after a check: start.start() on each ticket it may start, in order, while a session is free; a
    subtask that waits for its story's session goes there whatever the count. working: inside the working hours."""
    config, kept = start.config_of(host, state_dir), read.kept(state_dir)
    if not working or not usable(config, kept):
        return
    free, (story, stuck) = flow.at_once(config) - busy(state_dir), failed(state_dir, kept)
    if stuck:                                             # the same ticket again, once its hour is over
        if free > 0 and host.clock() >= clock.parse_stamp(stuck["at"]) + RETRY and \
                start.start(host, state_dir, on, acts, stuck["key"], auto=AUTO)[0] != 200:
            # refused (someone is on it now, or it left To Do): it holds Plan no more
            starts.settle(state_dir, story, stuck, {name: value for name, value in stuck.items() if name != "auto"})
        return
    for key, waits in candidates(state_dir, kept, who.facts(state_dir, on(config))):
        if not waits and free <= 0:
            continue
        status, _ = start.start(host, state_dir, on, acts, key, auto=AUTO)
        free -= status == 200 and not waits
