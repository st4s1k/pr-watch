"""Build by itself, the second step of My tickets' flow (flow.BUILD): after each check, inside the working hours, a
plan that waits for Build it (situation.py's "plan ready"; a story built as itself: its subtask's, storywork.py) is
built as if you had pressed Build it (start.build(): its
session told), for a ticket of up to Settings' points (flow.max_points(), 3 by default).
A ticket with more points, or with none, waits for your Build it, as with Build off; so does one you claimed. A Build
its session did not get goes to the Errors panel, and the next check tries again. A plan it takes has no Build it on its
row, and one that waits too long says so (buildwait.py)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import buildwait, failures, flow, read, situation, start, starts, storywork, view  # noqa: E402

BY = "Build by itself"                                 # in actions.log
TOLD = ("PR Watch: Build it. Your user's Build switch on My tickets says yes to the plan of a ticket of up to {most}, "
        "and {{key}} has {points}. " + start.BUILD_NOW)   # start.build() fills in the key
FAILED = "{key}: Build by itself did not reach PR Watch's session"   # in the Errors panel, followed by why


def build(host: Host, state_dir: str, acts: start.Acts, working: bool) -> None:
    """Build's turn after a check: start.build() on each plan that is ready of a small ticket, inside the working
    hours (working); one that still waits counts its wait (buildwait.wait()), also outside them."""
    config = start.config_of(host, state_dir)
    if not flow.on(config, flow.BUILD):
        return
    most = flow.max_points(config)
    kept = read.kept(state_dir)
    takes, rows = buildwait.taken(config, state_dir, kept), {row["key"]: row for row in kept.get("rows") or []}
    for story, record in starts.kept(state_dir).items():
        key = record.get("key")
        said = storywork.said(state_dir, story, record)
        if not key or not takes(record) or situation.of(record, said, None) != "plan ready":
            continue
        if not working:
            buildwait.wait(host, state_dir, story, said, working)
            continue
        told = TOLD.format(most=view.points(most), points=view.points(rows[key]["points"]))
        status, answer = start.build(host, state_dir, acts, key, told, by=BY)
        if status == 200:
            failures.worked(host, state_dir, FAILED.format(key=key))
            buildwait.started(host, state_dir, key)
        else:
            refused = answer.get("message") or "refused"
            failures.failed(host, state_dir, FAILED.format(key=key), refused)
            buildwait.wait(host, state_dir, story, said, working, refused)
