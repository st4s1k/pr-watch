#!/usr/bin/python3
"""Errors' record of a message to a session that did not go, or may not have (the door, bin/reviews/tell.py, writes
only actions.log: a plugin cannot reach prwatch.report). The callers of a ticket's answer (bin/ticketstart.py) and of a
chat message (bin/chatstart.py) share it."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import messenger  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402

SOURCE = "My tickets"                                  # the Errors panel's source of a send that failed
HINTS = {reviews.UNKNOWN: "It may still arrive: the session's log shows it. PR Watch does not send it again for 10 minutes.",
         "failed": "Send it again from the card, or paste it into the session's window."}


def checked(config, record, result):
    """`result` (status, notice) of the door, unchanged; one Errors record per session and message when the send failed
    or got no answer (status: the door's). A message that went, or a session that is gone, has none."""
    status, notice = result
    if status not in reviews.TOLD and status != messenger.UNREACHED:
        key = record.get("key") or "a ticket"
        prwatch.report(SOURCE, "warning", f"{key}: {record.get('what') or 'a message'} did not go to PR Watch's "
                                          f"session for sure: {notice}", fix_hint=HINTS.get(status, HINTS["failed"]),
                       state_dir=config["state_dir"], group=f"answer send {key}")
    return result
