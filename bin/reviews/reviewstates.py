"""The states of a teammate's PR you review, as a table of the state machine (core/statemachine.py) and its drawing
(core/statedraw.py): "Where it is" for a PR on the review bands. dev/specs/review-states.md has each state, its owner
and every move. REVIEWED is the table (named apart from passstates' `review`, one pass); LAYOUT places it, in the
words of statecheck PARTS is the drawing, SIZE its surface, VIEW the part of it to show. A move with `drawn` False is
a real one that no arrow shows (a rule, closing, merging, back to draft), so the picture stays readable."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.statedraw import Box, Group, Layout  # noqa: E402
from core.statemachine import Row, Table  # noqa: E402

WAIT = "Waits for a review"                            # the group: Queued (the app's turn) and Your turn (yours)
DUE = ("Queued", "Your turn")                          # where news puts a PR: Queued when Auto review takes it
OPEN = ("Draft", "Queued", "Your turn", "Reviewing now", "Ready for your approval", "Author's turn", "Approved",
        "Reviewed, nothing open", "Not reviewed")
QUIET = "Reviewed, nothing open"

REVIEWED = Table(
    "reviewed",
    [Row((None,), "Queued", ("author",), "opened"), Row((None,), "Your turn", ("author",), "opened"),
     Row((None,), "Draft", ("author",)),
     Row((None,), "Not reviewed", ("you",), "a rule", drawn=False),
     Row(("Draft",), "Queued", ("author",), "marked ready"), Row(("Draft",), "Your turn", ("author",), "marked ready"),
     Row(("Queued",), "Reviewing now", ("app",), "a free worker"),
     Row(("Your turn",), "Reviewing now", ("you",), "Review now"),
     Row(("Your turn",), "Queued", ("you", "app"), "Review now, or Auto review on"),
     Row(("Queued",), "Your turn", ("you", "app"), "Auto review off"),
     Row(("Ready for your approval", "Author's turn", "Approved", QUIET), "Reviewing now", ("you", "app"),
         "Review now", drawn=False),
     Row(("Reviewing now",), "Author's turn", ("session",), "something open"),
     Row(("Reviewing now",), "Ready for your approval", ("session",), "nothing open"),
     Row(("Reviewing now",), "Approved", ("session", "github"), "approved"),
     Row(("Reviewing now",), QUIET, ("session",)),
     Row(("Reviewing now",), "Queued", ("app",), "stopped, or out of time"),
     Row(("Reviewing now",), "Your turn", ("you", "app"), "stopped, or out of time"),
     Row(("Ready for your approval",), "Approved", ("you",), "you approve"),
     Row(("Ready for your approval",), "Author's turn", ("github",), "author must fix"),
     Row(("Ready for your approval",), "Queued", ("author", "github"), "a push or a comment"),
     Row(("Ready for your approval",), "Your turn", ("author", "github"), "a push or a comment"),
     Row(("Author's turn",), "Approved", ("github",), "approved"),
     Row(("Author's turn",), "Queued", ("author", "github"), "pushed or replied"),
     Row(("Author's turn",), "Your turn", ("author", "github"), "pushed or replied"),
     Row(("Approved",), "Author's turn", ("github",), "author must fix"),
     Row(("Approved",), "Queued", ("author", "github"), "a push or a comment"),
     Row(("Approved",), "Your turn", ("author", "github"), "a push or a comment"),
     Row(("Approved",), "Merged", ("author", "github"), "merged"),
     Row((QUIET,), "Approved", ("github",), "a teammate approves"),
     Row((QUIET,), "Author's turn", ("github",), "author must fix"),
     Row((QUIET,), "Queued", ("author", "github"), "a push or a comment"),
     Row((QUIET,), "Your turn", ("author", "github"), "a push or a comment"),
     Row((QUIET,), "Merged", ("author", "github"), "merged"),
     Row(OPEN[:-1], "Not reviewed", ("you",), "a rule", drawn=False),
     Row(("Not reviewed",), "Draft", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), "Queued", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), "Your turn", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), "Author's turn", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), "Approved", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), "Ready for your approval", ("you",), "the rule lifted", drawn=False),
     Row(("Not reviewed",), QUIET, ("you",), "the rule lifted", drawn=False),
     Row(OPEN, "Closed", ("author",), "closed", drawn=False),
     Row(("Draft", "Queued", "Your turn", "Reviewing now", "Ready for your approval", "Author's turn",
          "Not reviewed"), "Merged", ("author", "github"), "merged", drawn=False),
     Row(("Queued", "Your turn", "Reviewing now", "Ready for your approval", "Author's turn", "Approved", QUIET), "Draft",
         ("author",), "back to draft", drawn=False)],
    {"Queued": ("the app", "app"), "Your turn": ("you", "you"), "Draft": ("the author", "github"),
     "Reviewing now": ("review session", "session"), "Ready for your approval": ("you", "you"),
     "Author's turn": ("the author", "github"), "Approved": ("the author merges", "github"),
     QUIET: ("comments only", "github"), "Merged": ("the author, or auto-merge", "github"),
     "Not reviewed": ("a rule of yours", "you"), "Closed": ("the author", "stopped")})

LAYOUT = Layout(
    {"Draft": Box(510, 34, 210, 56),
     "Queued": Box(90, 152, 210, 72, ("Auto review on",)),
     "Your turn": Box(510, 152, 210, 72, ("Auto review off",)),
     "Reviewing now": Box(90, 290, 630, 56),
     "Author's turn": Box(90, 410, 210, 72, ("push, reply or resolve",)),
     "Ready for your approval": Box(510, 410, 210, 56),
     QUIET: Box(90, 560, 210, 72, ("in Quiet",)),
     "Approved": Box(510, 560, 210, 72, ("in Quiet",)),
     "Merged": Box(200, 690, 410, 56, end=True),
     "Closed": Box(90, 790, 210, 72, ("from any state",), dashed=True),
     "Not reviewed": Box(510, 790, 210, 72, ("Review now: comments only",))},
    groups={WAIT: Group(WAIT, 80, 140, 648, 96, DUE, out=False)},
    starts={WAIT: (404, 14), "Draft": (615, 14)},
    routes={("Reviewing now", QUIET): [(308, 346), (308, 578), (300, 578)],
            ("Reviewing now", "Approved"): [(490, 346), (490, 578), (510, 578)],
            ("Author's turn", WAIT): [(90, 446), (50, 446), (50, 210), (80, 210)],
            (QUIET, WAIT): [(90, 596), (20, 596), (20, 166), (80, 166)],
            ("Ready for your approval", WAIT): [(720, 438), (752, 438), (752, 210), (728, 210)],
            ("Approved", WAIT): [(720, 596), (782, 596), (782, 166), (728, 166)]},
    sides={("Reviewing now", "Approved"): -1})

SIZE = (810, 890)
VIEW = (0, 0, *SIZE)
PARTS = [("reviewed", REVIEWED, LAYOUT)]
