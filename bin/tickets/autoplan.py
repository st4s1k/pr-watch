"""Plan by itself, the first step of My tickets' flow (flow.PLAN): after each check, inside the working hours, PR Watch
starts its own session (storystart.start(), as Start does, so it plans and waits for Build it) on each story, and
each ticket of its own, with a To Do ticket of your active sprints that nobody is on and no open "is blocked by" link
holds (a story's own subtasks blocking each other go in order: order.py). A story is started, never its subtasks one
by one: its session takes them one at a time. It goes in the order of the tab's rows: the sprint that ends first
first, then Jira's rank. It starts one while fewer than Sessions at once (flow.at_once()) of its sessions plan or
build (busy(): one per story). A session counts from its start until its draft PR (step "pr"), also while it asks
you or waits for Build it. The others wait, and their row says "Queued · 1st" (queued()).
A session whose window ended by itself (a crash, a restart of the Mac: "crashed", with no Stop or merge) on a ticket
still yours is resumed once, by resumable(); a second end is yours to Resume, unless the Mac restarted since the
session was last written ("bootEnded"): that end is resumed again, once per restart.
What Plan leaves to you: a ticket PR Watch's session worked on before (its folder: it ended, failed or you stopped it),
yours to Resume; a story whose session ended on a subtask still open, or could not start on one still To Do (Resume or
Start it first). A story PR Watch's session holds takes its new subtasks into its waiting line, and no session. A
session Plan started that could not start holds Plan, as the same cause would fail the next ones too: Plan tries that
ticket again at the next check, or at once on your Start, and goes on once it starts, leaves your open tickets, or
someone else is on it. A Jira read that failed starts nothing: its rows may be old."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import checkround, clock  # noqa: E402
from core.host import Host  # noqa: E402
from core.words import ordinal  # noqa: E402
from newticket import api as newticket  # noqa: E402
from tickets import family, flow, read, search, start, starts, storystart, who, work  # noqa: E402

AUTO = start.BY_PLAN                                   # its starts' "auto" (start.STARTED)
QUEUED = "PR Watch plans it when a session is free (Sessions at once: {most})"   # a queued row's hover
HELD = "Plan waits: the session on {key} could not start. It tries again at the next check; Start tries now"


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
    """(story, record) of a session Plan started that could not start, on a ticket PR Watch may still start in the
    Jira read `kept` (family.opened(): not under someone else's story); ("", {}) for none."""
    keys = {row["key"] for head, left in family.opened(kept) for row in left or [head]}
    return next(((story, record) for story, record in starts.kept(state_dir).items() if record.get("auto") == AUTO
                 and record.get("state") == "failed" and record.get("key") in keys), ("", {}))


def taken(state_dir: str, held: dict) -> set:
    """The keys Plan leaves alone: those PR Watch's session worked on or holds, and those waiting for a story's."""
    return work.worked(state_dir) | {record.get("key") for record in held.values()} | \
        {key for record in held.values() for key in record.get("waiting") or []}


def place(state_dir: str, story: str, held: dict, rows: list) -> bool | None:
    """Whether the story's session holds it (True: its tickets wait, they take no session), or None when that
    session ended on a ticket still yours, or could not start on one still To Do (storystart.again(); rows: your
    tickets not done): Resume or Start that one first."""
    holder = held.get(story) or {}
    if not holder.get("key"):
        return False
    if starts.holds(holder, work.record(state_dir, holder["key"])):
        return True
    return None if storystart.again(holder, rows, story) else False


def free(row: dict, story: str | None, kin: set, left: set, found: dict) -> bool:
    """True for a To Do ticket of an active sprint that Plan may take: nobody is on it, no session of PR Watch's had
    or holds it (left: taken()), and nothing but its story's other subtasks (kin) blocks it."""
    return (row.get("sprint") or {}).get("state") == "active" and row.get("category") == search.TODO \
        and not set(row.get("blockedBy") or []) - kin and row["key"] not in left \
        and not who.first(found, row["key"], story)


def candidates(state_dir: str, kept: dict, found: dict) -> list:
    """[(story, waits, keys)] of the stories and tickets of their own Plan may start, in the rows' order: keys, the
    tickets it takes (a story's subtasks, or the ticket itself). kept: the Jira read (read.kept()); found:
    who.facts(). waits: a story PR Watch's session holds (its tickets take no session). A ticket the New ticket chat
    created is left to you: it shows as new and Start is yours."""
    rows, held = search.not_done(kept.get("rows") or []), starts.kept(state_dir)
    left, rank = taken(state_dir, held) | newticket.created(state_dir), {row["key"]: at for at, row in enumerate(rows)}
    listed = []
    for head, subs in family.opened(kept):
        story, kin = head["key"], {row["key"] for row in subs}
        keys = [row["key"] for row in subs or [head] if free(row, story if subs else None, kin, left, found)]
        if not keys:
            continue
        waits = place(state_dir, story, held, rows)
        if waits is not None:
            first = next(row for row in subs or [head] if row["key"] == keys[0])
            listed.append((search.soonest(first["sprint"], "end"), rank[keys[0]], story, waits, keys))
    return [(story, waits, keys) for _, _, story, waits, keys in sorted(listed)]


def resumable(state_dir: str, kept: dict) -> list:
    """[(story, record)] of the sessions that ended by itself and were not resumed by Plan yet, or that a restart of the
    Mac ended (start.sweep() marks "bootEnded"; a resume drops the mark), on a ticket still yours in the Jira read
    `kept`: not one you stopped, not one that merged."""
    open_keys = {row["key"] for row in search.not_done(kept.get("rows") or [])}
    return [(story, record) for story, record in starts.kept(state_dir).items()
            if record.get("state") == "ended" and record.get("crashed")
            and (not record.get("autoResumed") or record.get("bootEnded"))
            and not record.get("byYou") and record.get("key") in open_keys]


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
    lined = [story for story, waits, _ in candidates(state_dir, kept, found) if not waits]
    return {key: {"kind": "queued", "tone": "", "text": f"Queued · {ordinal(at)}", "title": title}
            for at, key in enumerate(lined, 1)}


def plan(host: Host, state_dir: str, on: Callable[[dict], dict], acts: start.Acts, working: bool) -> None:
    """Plan's turn after a check: storystart.start() on each story it may start, in order, while a session is free;
    the new subtasks of a story its session holds go into its waiting line whatever the count. working: inside the
    working hours."""
    config, kept = start.config_of(host, state_dir), read.kept(state_dir)
    if not working or not usable(config, kept):
        return
    room, (story, stuck) = flow.at_once(config) - busy(state_dir), failed(state_dir, kept)
    if stuck:                                             # the same ticket again, at the next check
        if room > 0 and checkround.due(state_dir, stuck.get("at")) and \
                start.start(host, state_dir, on, acts, stuck["key"], auto=AUTO)[0] != 200:
            # refused (someone is on it now, or it left To Do): it holds Plan no more
            starts.settle(state_dir, story, stuck, {name: value for name, value in stuck.items() if name != "auto"})
        return
    for story, record in resumable(state_dir, kept):      # once per crash or restart: the mark stays on every later Resume
        said = work.record(state_dir, record["key"])
        counts = said.get("step") != work.PUSH and not said.get("stopped")      # as busy() counts
        if counts and room <= 0:
            continue
        starts.settle(state_dir, story, record, dict(record, autoResumed=host.clock().strftime(clock.STAMP),
                                                         bootEnded=False))
        status, _ = start.start(host, state_dir, on, acts, record["key"], auto=AUTO)
        room -= status == 200 and counts
    for story, waits, keys in candidates(state_dir, kept, who.facts(state_dir, on(config))):
        if not waits and room <= 0:
            continue
        status, _ = storystart.start(host, state_dir, on, acts, story, auto=AUTO, only=keys)
        room -= status == 200 and not waits
