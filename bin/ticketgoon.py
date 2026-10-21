#!/usr/bin/python3
"""PR Watch's own session on a ticket, on Opus, idle with its steps still open: one message naming them, at most two a
task (bin/reviews/keepgoing.py: Anthropic's answer to Opus 5.5 ending a turn while work is owed). After each check of
the watcher (register()), for each start whose session runs: its step (pr-watch-ctl.sh step, tickets' work.py) says
what is open (OPEN). Not the plan written ("planned": it waits for Build it, yours) nor the PR's step (the
review's answers come to it, and it may wait for them); not while its question waits for your answer, Build it waits
for your approval in its window, it stopped before the push, or Claude Code's question dialog is open in its window.
The count is kept in the story's start, so a new start (Resume) counts again."""
import os
import sys
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
from core import clock  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402
from tickets import api as tickets  # noqa: E402

SOURCE = "ticketgoon"                                  # its failures' source in the Errors panel
FAILED = "The message to an idle ticket session broke"
PLAN = "reading the ticket, the plan in plan.md, then the step planned"
OPEN = {None: PLAN, "read": PLAN, "plan": "the plan in plan.md, then the step planned",
        "build": "the change, a test per criterion, the tests, the PR", "test": "the tests, then the PR"}


def items(state_dir, record):
    """The open items of the session of a start (`record`) as its ticket's step says them, "" when it is not owed
    a message: a step not in OPEN, its question open, a stop, Build it held, or a dialog open in its window."""
    said = tickets.work(state_dir, record["key"])
    if said.get("question") or said.get("stopped") or record.get("held") or said.get("step") not in OPEN:
        return ""
    if tickets.open_dialog(health.transcript(record["session"])):
        return ""
    return OPEN[said.get("step")]


def turn(config, now, type_into=None):
    """One message to each such session due (reviews.keep_going()); its count kept in its start, a line in
    actions.log for each sent."""
    state_dir, listed = config["state_dir"], None
    for story, record in tickets.started(state_dir).items():
        if not record.get("session") or int(record.get("nudged") or 0) >= reviews.KEEP_GOING_LIMIT:
            continue
        open_items = items(state_dir, record)
        if not open_items:
            continue
        listed = health.sessions() if listed is None else listed
        changed = dict(record)
        sent = reviews.keep_going(changed, record.get("tmux") or "", open_items, now, listed or [], type_into)
        if sent is None or not tickets.settle_start(state_dir, story, record, changed):
            continue
        prwatch.log_action(state_dir, f"{record['key']}: PR Watch's session on it went idle with its steps open; "
                           f"told to go on with {open_items} ({changed['nudged']} of {reviews.KEEP_GOING_LIMIT}, "
                           f"{sent})")


def after_check(config, now):
    """turn(), never raising: a failure goes to the Errors panel, and the next check tries again."""
    try:
        turn(config, now)
    except Exception as failure:                          # a full disk, a broken file: the next check tries again
        prwatch.report(SOURCE, "warning", f"{FAILED}: {prwatch.one_line(failure, 200)}",
                       detail=traceback.format_exc(), state_dir=config["state_dir"], recovers=True)
        return
    prwatch.recovered(SOURCE, FAILED, state_dir=config["state_dir"], prefix=True)


def register(host):
    """The turn after each check of the watcher (the host gives its time as a text stamp)."""
    host.on("check", lambda config, state_dir, at: after_check(dict(config, state_dir=state_dir),
                                                                clock.parse_stamp(at)))
