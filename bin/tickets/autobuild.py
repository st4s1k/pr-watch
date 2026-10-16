"""Build by itself, the second step of My tickets' flow (flow.BUILD): after each check, inside the working hours, a
plan that waits for Build it (situation.py's "plan ready"; a story built as itself: its subtask's, storywork.py) is
built as if you had pressed Build it (start.build(): its
session told), for a ticket of up to Settings' points (flow.max_points(), 3 by default).
A ticket with more points, or with none, waits for your Build it, as with Build off; so does one you claimed. A Build
its session did not get goes to the Errors panel, and the next check tries again."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import claims, failures, flow, read, search, situation, start, starts, storywork, view  # noqa: E402

BY = "Build by itself"                                 # in actions.log
TOLD = ("PR Watch: Build it. Your user's Build switch on My tickets says yes to the plan of a ticket of up to {most}, "
        "and {{key}} has {points}. " + start.BUILD_NOW)   # start.build() fills in the key
FAILED = "{key}: Build by itself did not reach PR Watch's session"   # in the Errors panel, followed by why


def small(row: dict | None, most: float) -> bool:
    """True for a ticket of up to `most` points; one with no points is never small."""
    points = flow.number((row or {}).get("points"))
    return points is not None and points <= most


def build(host: Host, state_dir: str, acts: start.Acts, working: bool) -> None:
    """Build's turn after a check: start.build() on each plan that is ready of a small ticket. working: inside the
    working hours."""
    config = start.config_of(host, state_dir)
    if not working or not flow.on(config, flow.BUILD):
        return
    most = flow.max_points(config)
    rows = {row["key"]: row for row in search.not_done(read.kept(state_dir).get("rows") or [])}
    for story, record in starts.kept(state_dir).items():
        key = record.get("key")
        row = rows.get(key) if key else None
        if not row or not small(row, most) or claims.claimed(state_dir, key, search.story(row)) or \
                situation.of(record, storywork.said(state_dir, story, record), None) != "plan ready":
            continue
        told = TOLD.format(most=view.points(most), points=view.points(row["points"]))
        status, said = start.build(host, state_dir, acts, key, told, by=BY)
        if status == 200:
            failures.worked(host, state_dir, FAILED.format(key=key))
        else:
            failures.failed(host, state_dir, FAILED.format(key=key), said.get("message") or "refused")
