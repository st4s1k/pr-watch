"""The one door for a message to a Claude session: tell(config, record, text, mark). It picks the way by the session's
state, sends once, and writes one line in actions.log (what, to whom, how, the result). A layers test
(tests/test_layers.py) fails any other send to a session or typing into its window.

- The session takes Claude Code's messages: the messenger (messages.py) sends it. A send that fails for another reason
  than a timeout is typed into the window once, when the session waits at its prompt.
- It takes none (a terminal one, an older Claude Code): the text is typed into its tmux window, only while the window
  shows an empty-looking input line and the session waits on no question (the keys would answer it). PR Watch types
  today for this: a "go on" after a pause (bin/pausepass.py), a dev session told it no longer has its ticket
  (bin/devend.py), the nudge to keep going (keepgoing.py) and your session's message to the review
  (bin/threadreview.py): each reaches a window with no socket.
- No process of it runs: "not reached", nothing is sent.

The one retry rule: a failure that is not a timeout goes to the window once; a timeout goes nowhere. A send that timed
out may still land once the busy session ends its turn (2026-10-16: an answer arrived three times; 2026-10-27: a
message twice, after a second send and a typed one). So it waits CHECK_AFTER s, reads the session's log for the mark,
and says UNKNOWN when it is not there: the caller looks at the log later (devtell.settle). The same mark asked again
within UNKNOWN_FOR s (Send pressed again, a next check) is UNKNOWN too, sent to nobody.

The message carries `mark`; the session's Claude Code log holding it means the session got it, so a mark found there
sends nothing."""
from __future__ import annotations

import hashlib
import os
import sys
import time
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log, messenger, paneinput, tmux  # noqa: E402
from health import api as health  # noqa: E402
from reviews import messages  # noqa: E402

Record = Dict[str, Any]                                # {name, session, where, tmux, key, what}
Result = Tuple[str, str]                               # (status, notice)

CHECK_AFTER = 20                                       # s after a send that got no answer: the log may hold it by then
TOLD = ("sent", "held")
UNKNOWN = "unknown"                                    # a send with no answer in time: it may still arrive
NO_ANSWER = "no answer in time; it may still arrive, so it is not sent twice"
GONE = ("its session is gone: no process of it runs. PR Watch marks it ended at its next check: then press Resume "
        "on its row and send your answer again")
TYPED = "typed into its window"
LOST = ("neither the send to its socket nor its window {window} took it. Open terminal on its card and paste your "
        "answer there: it stays in the box")
NO_PROMPT = "it takes no messages and its window shows no prompt"
TAIL = 4 << 20                                         # bytes of the log's end read for the mark
BY_MESSENGER, BY_TYPING, BY_NOTHING = "messenger", "typing", "nothing"
UNKNOWN_FILE = "tell-unknown.json"                     # in the state folder: {mark: when} of the sends with no answer
UNKNOWN_FOR = 600                                      # s a mark with no answer is not sent again, whoever asks


class Hands:
    """What a send reaches: the messenger, the session's list row and log, its window, the clock. send and found: a
    caller's (the tests'), else the messenger and Claude Code's list."""

    def __init__(self, send: Optional[Any] = None, found: Optional[List[Dict[str, Any]]] = None) -> None:
        self.given, self.found = send, found

    def send(self, config: Dict[str, Any], target: Record, text: str) -> Result:
        return (self.given or messages.send)(config, target, text)

    def row(self, session: Optional[str]) -> Optional[Dict[str, Any]]:
        return health.newest(session, health.sessions() if self.found is None else self.found)

    def log(self, session: Optional[str]) -> Optional[str]:
        return health.transcript(session) if session else None

    def window_gone(self, window: str) -> str:
        server = tmux.server_of(window)
        return (tmux.dead(window, server) or "") if server else "its window is gone"

    def screen(self, window: str) -> str:
        return paneinput.screen(window)

    def type_into(self, window: str, text: str, session_log: Optional[str]) -> str:
        return paneinput.type_into(window, text, session_log, paneinput.size(session_log))

    def pause(self, seconds: float) -> None:
        time.sleep(seconds)

    def now(self) -> float:
        return clock.clock().timestamp()


def arrived(session_log: Optional[str], mark: str) -> bool:
    """True when the session's log (its path, or None) holds `mark` in its last TAIL bytes."""
    if not session_log:
        return False
    try:
        with open(session_log, "rb") as source:
            source.seek(max(0, os.path.getsize(session_log) - TAIL))
            return mark.encode() in source.read()
    except OSError:
        return False


def no_answer(notice: Any) -> bool:
    """True for a send that got no answer in time (a timeout, or messenger's "no answer in N s"): the session was
    busy, not gone."""
    return "timed out" in str(notice) or "no answer in" in str(notice)


def unknown_marks(config: Dict[str, Any], now: float) -> Dict[str, float]:
    """The marks sent with no answer in the last UNKNOWN_FOR s, {mark: when}."""
    data = files.read_json(os.path.join(config["state_dir"], UNKNOWN_FILE)) or {}
    return {mark: when for mark, when in data.items() if now - when < UNKNOWN_FOR}


def mark_of(text: str) -> str:
    """The mark a message without one carries: a hash of its text, the form the session's log is read for."""
    return f"(message {hashlib.sha1(text.encode()).hexdigest()[:8]})"


def tell(config: Dict[str, Any], record: Record, text: str, mark: str = "",
         hands: Optional[Hands] = None) -> Result:
    """(status, notice) of `text` to the record's session: "sent" (the notice says TYPED when typed into its window),
    "held" with Claude Code's notice, UNKNOWN (no answer in time), messenger.UNREACHED with GONE, or "failed" with
    why. `mark`: what the message carries and the session's log is read for (default: a hash of the text)."""
    hands = hands or Hands()
    mark = mark or mark_of(text)
    if mark not in text:
        text = f"{text}\n\n{mark}"
    how, status, notice = deliver(config, record, text, mark, hands)
    key = record.get("key") or "a session"
    who = f"{record.get('what') or 'a message'} to {record.get('name') or 'its session'}"
    log.log_action(config["state_dir"], f"{key}: {who} {mark}: by {how}, {status}" + (f": {notice}" if notice else ""))
    return status, notice


def deliver(config: Dict[str, Any], record: Record, text: str, mark: str, hands: Hands) -> Tuple[str, str, str]:
    """(how, status, notice): the way chosen by the session's state, and its result."""
    session_log = hands.log(record.get("session"))
    if arrived(session_log, mark):
        return BY_NOTHING, "sent", ""                  # it got this message already: nothing goes again
    if mark in unknown_marks(config, hands.now()):
        return BY_NOTHING, UNKNOWN, NO_ANSWER          # a caller asking again (Send pressed, a next check): not twice
    row = hands.row(record.get("session"))
    if not row:
        return BY_NOTHING, messenger.UNREACHED, GONE
    if not row.get("messaging"):                       # a session file with a socket and the protocol (health)
        status, notice = typed(record, row, text, session_log, hands) or ("failed", NO_PROMPT)
        return BY_TYPING, status, notice
    target = {"name": record.get("name"), "session": record.get("session"), "cwd": record.get("where")}
    status, notice = hands.send(config, target, text)
    if status in TOLD:
        return BY_MESSENGER, status, notice
    if status == messenger.UNREACHED:
        return BY_MESSENGER, status, GONE
    if no_answer(notice):
        hands.pause(CHECK_AFTER)
        if arrived(session_log, mark):
            return BY_MESSENGER, "sent", ""
        now = hands.now()
        marks = dict(unknown_marks(config, now), **{mark: now})
        files.write_json(os.path.join(config["state_dir"], UNKNOWN_FILE), marks)
        return BY_MESSENGER, UNKNOWN, NO_ANSWER
    if arrived(session_log, mark):                     # the send failed after the message got there (2026-10-27)
        return BY_MESSENGER, "sent", ""
    result = typed(record, row, text, session_log, hands)
    if not result:
        return BY_MESSENGER, status, notice
    return BY_TYPING, result[0], (f"{result[1]} (the socket send said: {notice})" if result[0] == "failed" else result[1])


def typed(record: Record, row: Dict[str, Any], text: str, session_log: Optional[str], hands: Hands) -> Optional[Result]:
    """`text` typed into the session's tmux window, when it waits at its prompt: (status, notice), or None when it
    does not: its input line must be empty (a question dialog's "❯ 1. Yes" would take the keys as its answer; text
    half typed there would be joined; a busy window shows no input line)."""
    window = record.get("tmux") or row.get("tmux") or ""
    if not window:
        return None
    if hands.window_gone(window):
        return messenger.UNREACHED, GONE
    if row.get("waiting") or paneinput.input_line(hands.screen(window)) != "":
        return None
    if hands.type_into(window, text, session_log) == paneinput.SENT:
        return "sent", TYPED
    return "failed", LOST.format(window=window)
