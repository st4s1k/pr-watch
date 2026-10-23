"""Where PR Watch's own session on a ticket is, as one name: the row's words (own.py) and the card's (card.py) are each
a table of these names, so the two always tell the same state. RULES in the order they win: its delivery finished
("done": PR Watch ends the session when the PR merges, so an ended record of a finished delivery is done, not
something to resume); its start ("starting", "failed", "ended"); then, while it runs, a ticket that left you before the push ("left"), Claude Code's own question
dialog open in its window ("dialog": the record's, own.lines()), a question for you, on the ticket or, for a story
built as itself, on one of its subtasks ("asks": storywork.py's "told"), your answer Claude Code holds for your
approval ("answer held"), Build it held the same way ("build held"), any other prompt in its window that waits for
you ("prompt": the record's "prompt", own.lines()), a plan that waits for Build it ("plan ready"), its merge seen ("finishing", delivery.py), its PR open ("pr": its link stays), a question for
someone else that blocks it ("blocked": own.lines()' "blocking", questions.blocking(); after your own steps, so it
never hides Build it), your answer told ("answered"), then its step: "planning" or "building"."""
from __future__ import annotations

PLANNING = (None, "read", "plan")                      # the steps before its plan is written
RULES = (   # (name, holds(record, said, pr)): the first that holds names it
    ("done", lambda record, said, pr: said.get("step") == "done"),
    ("starting", lambda record, said, pr: record.get("state") == "starting"),
    ("failed", lambda record, said, pr: record.get("state") == "failed"),
    ("ended", lambda record, said, pr: record.get("state") == "ended"),
    ("left", lambda record, said, pr: bool(said.get("stopped"))),
    ("dialog", lambda record, said, pr: bool(record.get("dialog"))),
    ("asks", lambda record, said, pr: bool(said.get("question")) or any(one.get("question")
                                                                        for one in said.get("told") or [])),
    ("answer held", lambda record, said, pr: bool(held_answer(said))),
    ("build held", lambda record, said, pr: said.get("step") == "planned" and bool(record.get("held"))),
    ("prompt", lambda record, said, pr: bool(record.get("prompt"))),
    ("plan ready", lambda record, said, pr: plan_waits(record, said)),
    ("finishing", lambda record, said, pr: said.get("step") == "finishing"
     or said.get("step") == "pr" and bool(said.get("merged"))),
    ("pr", lambda record, said, pr: said.get("step") == "pr" and bool(pr)),
    ("blocked", lambda record, said, pr: bool(said.get("blocking"))),
    ("answered", lambda record, said, pr: bool(said.get("answer"))),
    ("planning", lambda record, said, pr: said.get("step") in PLANNING),
    ("building", lambda record, said, pr: True),
)
NAMES = tuple(name for name, _ in RULES)


def held_answer(said: dict) -> str:
    """Claude Code's notice while it holds your answer for your approval, on the ticket or, for a story built as
    itself, on any of its subtasks (storywork.py's "told"); "" for none."""
    return next((one["answerHeld"] for one in [said, *(said.get("told") or [])]
                 if one.get("answer") and one.get("answerHeld")), "")


def plan_waits(record: dict, said: dict) -> bool:
    """True while a written plan waits for Build it: no Build it yet, or one said for another ticket's plan before
    this one (a story built as itself plans each subtask in turn: storywork.py's "on", the record's "builtFor")."""
    if said.get("step") != "planned":
        return False
    if not record.get("build"):
        return True
    on, built = said.get("on") or record.get("key"), record.get("builtFor") or record.get("key")
    return on != built and record["build"] < (said.get("stepAt") or "")


def of(record: dict, said: dict, pr: dict | None) -> str:
    """One of NAMES. record: starts.py's; said: work.record(); pr: your PR that names the key, or None."""
    return next(name for name, holds in RULES if holds(record, said, pr))
