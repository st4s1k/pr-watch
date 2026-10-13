"""Where PR Watch's own session on a ticket is, as one name: the row's words (own.py) and the card's (card.py) are
each a table of these names, so the two always tell the same state. RULES in the order they win: its start
("starting", "failed", "ended"); then, while it runs, a ticket that left you before the push ("left"), a question
for you ("asks"), your answer Claude Code holds for your approval ("answer held"), Build it held the same way ("build
held"), any other prompt in its window that waits for you ("prompt": the record's "prompt", own.lines()), a plan that
waits for Build it ("plan ready"), its PR open ("pr": its link stays), your answer told ("answered"), then its step:
"planning" or "building"."""
from __future__ import annotations

PLANNING = (None, "read", "plan")                      # the steps before its plan is written
RULES = (   # (name, holds(record, said, pr)): the first that holds names it
    ("starting", lambda record, said, pr: record.get("state") == "starting"),
    ("failed", lambda record, said, pr: record.get("state") == "failed"),
    ("ended", lambda record, said, pr: record.get("state") == "ended"),
    ("left", lambda record, said, pr: bool(said.get("stopped"))),
    ("asks", lambda record, said, pr: bool(said.get("question"))),
    ("answer held", lambda record, said, pr: bool(said.get("answer") and said.get("answerHeld"))),
    ("build held", lambda record, said, pr: said.get("step") == "planned" and bool(record.get("held"))),
    ("prompt", lambda record, said, pr: bool(record.get("prompt"))),
    ("plan ready", lambda record, said, pr: said.get("step") == "planned" and not record.get("build")),
    ("pr", lambda record, said, pr: said.get("step") == "pr" and bool(pr)),
    ("answered", lambda record, said, pr: bool(said.get("answer"))),
    ("planning", lambda record, said, pr: said.get("step") in PLANNING),
    ("building", lambda record, said, pr: True),
)
NAMES = tuple(name for name, _ in RULES)


def of(record: dict, said: dict, pr: dict | None) -> str:
    """One of NAMES. record: starts.py's; said: work.record(); pr: your PR that names the key, or None."""
    return next(name for name, holds in RULES if holds(record, said, pr))
