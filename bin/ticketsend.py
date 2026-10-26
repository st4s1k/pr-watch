#!/usr/bin/python3
"""Your answer on My tickets to PR Watch's own session on a ticket (bin/tickets/answer.py, through ticketstart's
Acts.tell with `once`), and a chat message to its session (bin/chatstart.py), sent so that it arrives, and arrives once.

`once` is a mark the message carries (the answer's id: the same text to the same question has the same one). The
session's Claude Code log holding it means the session got it: a press of an answer it got already sends nothing, and
a send that failed but was delivered after all (seen 2026-10-16: the send timed out while the session's prompt hook
stalled, and the answer arrived later, three times, from three senders) is not sent again. A send that fails is tried
once more after RETRY_AFTER s, then typed into the session's tmux window, the second road (core/paneinput.py). Only a
session with no process left is gone: then nothing is tried, and the words say what to do. Errors records each send
that failed, with the session's socket and how long it waited.

Any other message (Build it) goes as before: one messenger send (reviews.send)."""
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import prwatch  # noqa: E402
from core import messenger, paneinput  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402

RETRY_AFTER = 20                                       # s before the second send: the session may end its turn
TOLD = ("sent", "held")
SOURCE = "My tickets"                                  # the Errors panel's source of a send that failed
GONE = ("its session is gone: no process of it runs. PR Watch marks it ended at its next check: then press Resume "
        "on its row and send your answer again")
TYPED = "typed into its window"
LOST = ("neither the send to its socket nor its window {window} took it. Open terminal on its card and paste your "
        "answer there: it stays in the box")
TAIL = 4 << 20                                         # bytes of the log's end read for the mark


class Hands:
    """What a send reaches: the messenger, the session's socket and log, its window, the clock."""

    def send(self, config, target, text):
        return reviews.send(config, target, text)

    def socket(self, target):
        return messenger.socket_of(target, health)

    def log(self, session):
        return health.transcript(session)

    def window_gone(self, window):
        return devhands.how_ended(window)

    def type_into(self, window, text, log):
        return paneinput.type_into(window, text, log, paneinput.size(log))

    def pause(self, seconds):
        time.sleep(seconds)

    def clock(self):
        return time.monotonic()


def arrived(log, once):
    """True when the session's log (its path, or None) holds the mark `once` in its last TAIL bytes."""
    try:
        with open(log, "rb") as source:
            source.seek(max(0, os.path.getsize(log) - TAIL))
            return once.encode() in source.read()
    except (OSError, TypeError):
        return False


def timed_out(notice):
    """True for a send that timed out: the session may be busy, and the message may yet arrive (findings' road)."""
    return "timed out" in str(notice)


def no_answer(notice):
    """True for a send that got no answer in time (timed_out()'s words, or messenger's "no answer in N s"): the session
    was busy, not gone, and the message may be sent again once it is idle."""
    return timed_out(notice) or "no answer in" in str(notice)


def tell(config, record, text, once="", hands=None, retry=None):
    """(status, notice) of `text` to the record's session ({name, session, where, tmux}): "sent" (its notice says when
    typed into its window, or "" ), "held" with Claude Code's notice, "not reached" with GONE, or "failed" with why.
    Without `once`: one messenger send. retry(notice): False for a failure not worth a second send (default: every
    one is); record["what"] names what is sent in Errors (default "your answer"); record["quiet"]: no record of a failed try."""
    hands = hands or Hands()
    target = {"name": record.get("name"), "session": record.get("session"), "cwd": record.get("where")}
    if not once:
        return hands.send(config, target, text)
    log = hands.log(record.get("session"))
    if arrived(log, once):
        return "sent", ""                                 # it got this answer already: nothing goes again
    for attempt in range(2):
        if attempt:
            hands.pause(RETRY_AFTER)
            if arrived(log, once):
                return "sent", ""
        began = hands.clock()
        status, notice = hands.send(config, target, text)
        if status in TOLD:
            return status, notice
        if status == messenger.UNREACHED:
            return status, GONE
        failed(config, record, f"the send to {hands.socket(target) or 'its socket'} failed after "
                               f"{hands.clock() - began:.0f} s: {notice}")
        if retry and not retry(notice):
            return status, notice
        if arrived(log, once):
            return "sent", ""                             # delivered after all
    return by_window(config, record, text, log, hands)


def by_window(config, record, text, log, hands):
    """The second road: `text` typed into the session's tmux window."""
    window = record.get("tmux") or ""
    ended = hands.window_gone(window) if window else "it has no window"
    if ended:
        return messenger.UNREACHED, GONE
    typed = hands.type_into(window, text, log)
    if typed == paneinput.SENT:
        return "sent", TYPED
    failed(config, record, f"typing it into its window {window}: {typed}")
    return "failed", LOST.format(window=window)


def failed(config, record, why):
    """Errors records one send that failed (not for a record marked "quiet": its caller reports the end result)."""
    if record.get("quiet"):
        return
    key = record.get("key") or "a ticket"
    prwatch.report(SOURCE, "warning", f"{key}: {record.get('what') or 'your answer'} did not go to PR Watch's session: {why}",
                   fix_hint="PR Watch tries again, then types it into its window.", state_dir=config["state_dir"],
                   group=f"answer send {key}")
