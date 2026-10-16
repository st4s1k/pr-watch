"""A ready plan Build by itself takes (autobuild.py), while it waits: its row has no Build it and says "Builds by itself
· waiting since 20:31" (when its plan was written, in local time). Once it has waited LATE inside the working hours,
the row turns amber, "Builds by itself · waiting 12 min, longer than usual", and one Errors record (source "My
tickets", one per ticket) says which ticket waits and why: what refused its last try (its session did not get Build
it, or Build it was said already). The record goes when the build starts. The minutes count from the first
check inside the hours that saw the plan wait (the start's record's "waitFrom"), never from before its plan was
written; a check outside the hours drops it, so the count starts again with the hours. All of it comes from the switch
and the start's record: no session is asked."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import claims, failures, flow, search, starts  # noqa: E402

LATE = timedelta(minutes=10)                           # a wait longer than usual, inside the working hours
FROM, WHY = "waitFrom", "waitWhy"                      # the start's record: since when it waits inside the hours, why
LONG = "{key}: Build by itself waits {minutes} min, longer than usual: {why}"   # the Errors record


def small(row: dict | None, most: float) -> bool:
    """True for a ticket of up to `most` points; one with no points is never small."""
    points = flow.number((row or {}).get("points"))
    return points is not None and points <= most


def takes(config: dict, state_dir: str, row: dict | None) -> bool:
    """True when Build by itself builds the ticket's ready plan: its switch is on, the ticket has up to Settings'
    points, and you did not claim it."""
    return bool(row) and flow.on(config, flow.BUILD) and small(row, flow.max_points(config)) and \
        not claims.claimed(state_dir, row["key"], search.story(row))


def taken(config: dict, state_dir: str, kept: dict) -> Callable[[dict], bool]:
    """takes() of a start's record ({"key"}), by the Jira read `kept` (read.kept()): its open rows."""
    rows = {row["key"]: row for row in search.not_done(kept.get("rows") or [])}
    return lambda record: takes(config, state_dir, rows.get(record.get("key") or ""))


def waited(record: dict, said: dict, now: datetime) -> timedelta | None:
    """How long the plan has waited inside the working hours, or None while no check inside them saw it wait (a
    "waitFrom" older than the plan is a plan's before: storywork.py's next subtask)."""
    since, ready = record.get(FROM), said.get("stepAt") or ""
    seconds = clock.since(since, now) if since and since >= ready else None
    return timedelta(seconds=seconds) if seconds is not None else None


def local(stamp: str | None) -> str:
    """"20:31": a stamp in local time, "" for none."""
    try:
        return clock.parse_stamp(stamp or "").astimezone().strftime("%H:%M")
    except ValueError:
        return ""


def line(record: dict, said: dict, now: datetime) -> dict:
    """The row's words, own.py's shape: "waiting since", or amber once it waited LATE."""
    took = waited(record, said, now)
    if took is not None and took >= LATE:
        return {"kind": "asks", "text": f"Builds by itself · waiting {int(took.total_seconds() // 60)} min, longer "
                "than usual", "title": record.get(WHY) or ""}
    since = local(said.get("stepAt"))
    return {"kind": "waits", "text": "Builds by itself · waiting" + (f" since {since}" if since else ""),
            "title": "Build by itself is on: PR Watch says Build it for you"}


def wait(host: Host, state_dir: str, story: str, said: dict, working: bool, refused: str = "") -> None:
    """After Build by itself's turn left the story's plan waiting: inside the hours (working) its record keeps since
    when (once) and why (refused: why this check's try was refused), and a wait of LATE goes to the Errors panel;
    outside them its count is dropped."""
    record = starts.kept(state_dir).get(story) or {}
    key, now = record.get("key"), host.clock()
    if not key:
        return
    if not working:
        if FROM in record:
            starts.settle(state_dir, story, record, {name: value for name, value in record.items()
                                                     if name not in (FROM, WHY)})
        return
    kept = dict(record, **{WHY: refused})
    if waited(record, said, now) is None:
        kept[FROM] = now.strftime(clock.STAMP)
    if kept != record and starts.settle(state_dir, story, record, kept):
        record = kept
    took = waited(record, said, now)
    if took is not None and took >= LATE:
        host.report(failures.SOURCE, "warning", LONG.format(key=key, minutes=int(took.total_seconds() // 60),
                                                            why=refused),
                    fix_hint="To build it yourself, turn Build by itself off: its row shows Build it again.",
                    state_dir=state_dir, recovers=True, group=group(key))


def started(host: Host, state_dir: str, key: str) -> None:
    """The build started: its wait's Errors record goes."""
    host.recovered(failures.SOURCE, "", state_dir=state_dir, group=group(key))


def group(key: str) -> str:
    return f"build waits {key}"
