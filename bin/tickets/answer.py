"""Your answer to the question PR Watch's own session on a ticket asks (the card's Question: the answer box and Send),
from the Mac or the phone. It goes to the session through the one door (`acts.tell`, bin/reviews/tell.py), as a
finding's thread tells your PR's session; one longer than INLINE goes in the ticket's folder (FILE) and the message
names it, as the messenger's model copies a message by hand within its time limit. Then it is kept in the question's
place (work.answered()), so the row stops asking you. A message Claude Code holds for your approval is kept too, with
its notice: the card says to approve it in its session, and the row and Errors say so. One press at a time per
ticket; one line in actions.log. The message carries the answer's mark (MARK: the same words to the same question
have the same one), so the answer arrives once: sent once, never again once the session's log holds it
(bin/reviews/tell.py). One that does not arrive stays in the card's box (work.unsent()); a session that is gone
says so, and what to do (tell.GONE)."""
from __future__ import annotations

import hashlib
import os
import sys
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import decisions, flowtables, read, start, starts, states, work  # noqa: E402

LONGEST = decisions.LONGEST                            # characters of an answer: a pasted Slack or Jira thread fits
INLINE = 2000                                          # characters an answer may have to go in the message itself
FILE = "answer.md"                                     # a longer one, in the ticket's folder
MARK = "(answer {id})"                                 # in the message's first line: the answer's mark
ANSWER = ("PR Watch: your user answered your question on My tickets {mark}.\nYour question: {question}\nTheir answer: "
          "{text}\nGo on with {key} by the pr-implement skill.")
ROUND = ("PR Watch: your user answered your round of questions on My tickets {mark}.\n{text}\nGo on with {key} by the "
         "pr-implement skill.")
LONG = ("PR Watch: your user answered your question on My tickets {mark}.\nYour question: {question}\nTheir answer is "
        "long, so it is in {path}: read all of it.\nGo on with {key} by the pr-implement skill.")
_sending, _lock = set(), threading.Lock()             # the tickets whose answer is on its way: a second press waits


def answer(host: Host, state_dir: str, acts: start.Acts, key: str, text: str) -> tuple:
    """Send on ticket `key`'s card: (200, {"ok": True}) once its session got `text` (or holds it for your approval),
    else (4xx, {"ok": False, "message": why})."""
    text = (text or "").strip()
    if not text or len(text) > LONGEST:
        return 400, start.no(f"An answer is 1 to {LONGEST} characters")
    record, refused = session_of(state_dir, key)
    if refused:
        return refused
    question = work.record(state_dir, key).get("question")
    if not question:
        return 409, start.no("It asks you nothing now")
    return once(key, lambda: told(host, state_dir, acts, record, key, question, text))


def session_of(state_dir: str, key: str) -> tuple:
    """(the start's record of the session on ticket `key`, None), or (None, the 409 refusal) when none runs. A story's
    session asks under a subtask's key too."""
    _, record = starts.holding(state_dir, key, read.story_of(state_dir, key))
    if not record or record.get("state") != "started":
        return None, (409, start.no(f"PR Watch's session is not on {key}"))
    return record, None


def once(key: str, press) -> tuple:
    """press() for ticket `key`, or the refusal "Your answer is on its way" while another press on it runs."""
    with _lock:
        if key in _sending:
            return 409, start.no("Your answer is on its way")
        _sending.add(key)
    try:
        return press()
    finally:
        with _lock:
            _sending.discard(key)


def told(host: Host, state_dir: str, acts: start.Acts, record: dict, key: str, question: str, text: str,
         round: list | None = None) -> tuple:
    """`text` to the session; kept in the question's place (work.answered(), `round`: answerround.py's) once it got it."""
    try:
        status, notice = acts.tell(start.config_of(host, state_dir), record,
                                   message(state_dir, key, question, text, round), once=mark(key, question, text))
    except Exception as failure:                          # the messenger broke, or the file was not written: nothing told
        status, notice = "failed", log.one_line(failure, 160)
    if status not in start.TOLD:
        work.unsent(state_dir, key, question, text)       # the box keeps it till it arrives
        return 409, start.no(f"Its session did not get your answer: {notice}")
    held = (notice or "it waits for your approval") if status == start.HELD else ""
    kept = work.answered(state_dir, key, question, text, host.clock(), held, round)   # False: it moved on meanwhile
    if kept:
        flowtables.answered(state_dir, key, states.BY_YOU)
    host.log(state_dir, f"{key}: your answer on My tickets went to PR Watch's session" +
             ("" if kept else " after it moved on") + (": it holds it for your approval" if held else ""))
    if held:
        host.report(start.SOURCE, "info", f"{key}: your answer waits for your approval in PR Watch's session",
                    fix_hint=f"Approve it in its window, {record.get('tmux')}, on PR Watch's tmux server: Open "
                    "terminal on the ticket's card. Claude Code holds a message between sessions in different "
                    "permission modes.", state_dir=state_dir, group=f"answer {key}")
    return 200, {"ok": True}


def message(state_dir: str, key: str, question: str, text: str, round: list | None = None) -> str:
    """The message to its session: the answer in it, or one longer than INLINE written to the ticket's folder and
    named. A round of questions (answerround.py) has its own words. OSError when that file cannot be written."""
    if len(text) <= INLINE:
        return (ROUND if round else ANSWER).format(mark=mark(key, question, text), question=question, text=text, key=key)
    path = os.path.join(work.folder(state_dir, key), FILE)
    files.write_text(path, text)
    return LONG.format(mark=mark(key, question, text), question=question, key=key, path=path)


def mark(key: str, question: str, text: str) -> str:
    """MARK of your answer `text` to `question` on ticket `key`: the same for the same words."""
    return MARK.format(id=hashlib.sha256("\0".join((key, question, text)).encode()).hexdigest()[:10])
