"""Your answers to a round of questions PR Watch's session asks on a ticket (`prw ask`, work.ask() with a list): each
question has its recommended answer and why; on the card you Accept it, write your own, or Accept all. Each press
(POST /api/tickets/mark) sets, writes or clears answers in the ticket's record ("marks": one entry per question, None
or {"text", "accepted"}), kept on this side so a reload shows them; the session hears nothing until the last question
has an answer. Then the whole round goes as one message through answer.told(), each question with its answer, in order,
and which were accepted. The last answer is never kept before the session got the message: a refused send leaves that
question open, with the refusal."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import answer, start, work  # noqa: E402


def marked(questions: list, kept: list, asked: list) -> list:
    """The marks after `asked` on a copy of `kept`, a mark per question (None: open). asked: {"n": the question's
    place, "accept": True} (its recommended answer; one already written is left as it is: Accept all never overwrites
    one), {"n", "text"} (your own words) or {"n", "clear": True}. ValueError for a place out of range, an Accept on
    a question with no recommended answer, or words that are no answer."""
    marks = list(kept) if len(kept) == len(questions) else [None] * len(questions)
    for one in asked:
        n = one.get("n")
        if not isinstance(n, int) or isinstance(n, bool) or not 0 <= n < len(questions):
            raise ValueError("There is no such question")
        if one.get("clear") is True:
            marks[n] = None
        elif one.get("accept") is True:
            recommended = questions[n].get("recommended")
            if not recommended:
                raise ValueError("It has no recommended answer to accept")
            if not (marks[n] and not marks[n]["accepted"]):
                marks[n] = {"text": recommended, "accepted": True}
        else:
            text = str(one.get("text") or "").strip()
            if not text or len(text) > answer.LONGEST:
                raise ValueError(f"An answer is 1 to {answer.LONGEST} characters")
            marks[n] = {"text": text, "accepted": False}
    return marks


def composed(questions: list, marks: list) -> str:
    """The round as one text: each question, in order, with its answer and whether you accepted its recommendation."""
    return "\n".join(
        f"{n}. {one['question']}\n   " + (f"Accepted your recommended answer: {mark['text']}" if mark["accepted"]
                                          else f"Their answer: {mark['text']}")
        for n, (one, mark) in enumerate(zip(questions, marks), 1))


def mark(host: Host, state_dir: str, acts: start.Acts, key: str, asked: list) -> tuple:
    """The press on ticket `key`'s card: (200, {"ok": True}) once `asked` (marked()) is kept, and the round told when
    that was the last open question; else (4xx, {"ok": False, "message": why})."""
    record, refused = answer.session_of(state_dir, key)
    if refused:
        return refused
    return answer.once(key, lambda: _mark(host, state_dir, acts, record, key, asked if isinstance(asked, list) else []))


def _mark(host: Host, state_dir: str, acts: start.Acts, record: dict, key: str, asked: list) -> tuple:
    kept = work.record(state_dir, key)
    questions, question = kept.get("questions"), kept.get("question")
    if not questions:
        return 409, start.no("It asks you nothing now")
    try:
        marks = marked(questions, kept.get("marks") or [], [one for one in asked if isinstance(one, dict)])
    except ValueError as why:
        return 400, start.no(str(why))
    if None in marks:
        if not work.keep_marks(state_dir, key, question, marks):
            return 409, start.no("It asks you nothing now")
        host.log(state_dir, f"{key}: your answers on My tickets are kept: {sum(m is not None for m in marks)} of {len(marks)}")
        return 200, {"ok": True}
    sent = [{"question": one["question"], "answer": got["text"], "accepted": got["accepted"]}
            for one, got in zip(questions, marks)]
    return answer.told(host, state_dir, acts, record, key, question, composed(questions, marks), round=sent)
