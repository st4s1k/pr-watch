"""Build by itself, the second step of My tickets' flow (flow.BUILD): after each check, inside the working hours, a
plan that waits for Build it (situation.py's "plan ready"; a story built as itself: its subtask's, storywork.py) is
built as if you had pressed Build it (start.build(): its
session told), whatever its points. A ticket you claimed waits for your Build it, as with Build off. A Build
its session did not get goes to the Errors panel, and the next check tries again. A plan it takes has no Build it on its
row, and one that waits too long says so (buildwait.py)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import usagewait  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import buildwait, failures, flow, read, situation, start, starts, storywork  # noqa: E402

BY = "Build by itself"                                 # in actions.log
TOLD = "PR Watch: Build it. Your user's Build switch on My tickets says yes to the plan of {key}. " + start.BUILD_NOW
FAILED = "{key}: Build by itself did not reach PR Watch's session"   # in the Errors panel, followed by why


def build(host: Host, state_dir: str, acts: start.Acts, working: bool) -> None:
    """Build's turn after a check: start.build() on each plan that is ready, inside the working
    hours (working); one that still waits counts its wait (buildwait.wait()), also outside them."""
    config = start.config_of(host, state_dir)
    if not flow.on(config, flow.BUILD):
        return
    takes = buildwait.taken(config, state_dir, read.kept(state_dir))
    for story, record in starts.kept(state_dir).items():
        key = record.get("key")
        said = storywork.said(state_dir, story, record)
        if not key or not takes(record) or situation.of(record, said, None) != "plan ready":
            continue
        if not working:
            buildwait.wait(host, state_dir, story, said, working)
            continue
        if host.held(config, usagewait.BUILDING, host.clock()):   # a Usage tab limit: the next turn tries again, no failure
            continue
        status, answer = start.build(host, state_dir, acts, key, TOLD, by=BY)
        if status == 200:
            failures.worked(host, state_dir, FAILED.format(key=key))
            buildwait.started(host, state_dir, key)
        else:
            refused = answer.get("message") or "refused"
            failures.failed(host, state_dir, FAILED.format(key=key), refused)
            buildwait.wait(host, state_dir, story, said, working, refused)
