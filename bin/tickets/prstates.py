"""A PR's states as the ticket state machine draws them inside the step "pr" (states.STEP): a Table kept log-only at
each check, with each entry's last moves (prkeep.py). Its items (findings, comments, handed changes, failing checks,
conflicts) move behind the door in a later step of the ticket state machine; until then this list, from
dev/specs/ticket-state-machine.html, is what the docs page shows (statepage.py)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.statemachine import LONG, Row, Table  # noqa: E402

OPEN = ("In review", "Fixing", "Waits for GitHub", "Pushing", "Staged", "Your call")   # a conflict, falling behind
                                                       # main or a failed check can come from any of these


SIDE = ("Held", "Behind main", "Conflicts with main", "Check failing", "Your call", "Reworking", "Chat",
        "Merge refused")                               # the states a PR is in on the side: never on the way to Merged


ANY = ("Draft", "Merging", *OPEN, *(state for state in SIDE if state not in OPEN))   # every state but Merged, Closed

TRUTH = {**{state: ("open", "conflicts", "failing") for state in ANY},   # what GitHub may say while a state is kept
         "Waits for GitHub": ("open",), "Merging": ("open", "merged", "gone"), "Merged": ("merged", "gone"),
         "Closed": ("gone",)}


def _back(frm: str, words: str) -> list:
    """Rows from `frm` to each open state: back to where it was."""
    return [Row((frm,), state, (), words) for state in OPEN]


PR = Table(
    "pr",
    [Row(("Draft",), "In review"),
     Row(("Draft",), "Waits for GitHub", words="marked ready, nothing open"),
     Row(("In review",), "Fixing", words="findings"),
     Row(("In review",), "Pushing", words="fixes staged"),
     Row(("Waits for GitHub",), "Fixing", words="a comment"),
     Row(("Fixing",), "Staged", words="fixes staged"),
     Row(("Fixing",), "Pushing", words="fixes staged, Auto-push on"),
     Row(("Pushing",), "Staged", words="a newer fix to read"),
     Row(("Fixing",), "In review", words="pushed"),
     Row(("Fixing",), "Waits for GitHub", words="nothing open"),
     Row(("Pushing",), "Waits for GitHub"),
     Row(("Pushing",), "Fixing"),
     Row(("Fixing",), "Your call"),
     Row(("Your call",), "Fixing"),
     Row(("Staged",), "Pushing", words="Auto-push turned on"),
     Row(("Pushing",), "In review", words="review reads it"),
     Row(("In review",), "Waits for GitHub", words="nothing open"),
     Row(("Waits for GitHub",), "In review", words="a new head to read"),
     Row(("Staged", "Your call"), "In review"),
     Row(OPEN, "Held"),
     *_back("Held", ""),
     Row(("Held",), "Behind main"),
     Row(("Held",), "Conflicts with main"),
     Row(("Held",), "Check failing"),
     Row(("Behind main", "Conflicts with main", "Check failing"), "Held"),
     Row(OPEN, "Behind main", words="main moved"),
     *_back("Behind main", "rebased"),
     Row(("Behind main",), "Conflicts with main", words="conflict"),
     Row(OPEN, "Conflicts with main", words="conflicts"),
     *_back("Conflicts with main", "solved"),
     Row(OPEN, "Check failing", words="a check failed"),
     *_back("Check failing", "fixed"),
     Row(("Chat",), "Reworking", words="the PR needs a change"),
     Row(("Reworking",), "Pushing", words="staged"),
     Row(("Waits for GitHub",), "Merging", words="approved and green"),
     Row(("Merging",), "Merged", words="squash"),
     Row(("Merging",), "Merge refused", words="refused"),
     Row(("Merge refused",), "Merging", words="once more"),
     Row(ANY, "Merged", ("check",), "merged on GitHub", drawn=False),
     Row(ANY, "Closed", ("check",), "closed on GitHub", drawn=False)],
    {"In review": ("review session · reads it", "session"), "Fixing": ("your session first", "session"),
     "Waits for GitHub": ("CI, teammates · approve", "github"), "Pushing": ("app · one commit", "app"),
     "Staged": ("app · waits", "app"), "Your call": ("you · 3 rounds, no deal", "you"),
     "Behind main": ("app", "app"), "Conflicts with main": ("conflict session", "session"),
     "Check failing": ("check session", "session"), "Draft": ("you", "you"), "Held": ("you", "you"),
     "Reworking": ("build session", "session"), "Chat": ("you and build session", "you"),
     "Closed": ("", "stopped"), "Merge refused": ("you", "stopped"), "Merging": ("app · Auto-merge", "app"),
     "Merged": ("ticket goes to Finishing", "session")},
    limits={"Draft": LONG, "In review": 10, "Waits for GitHub": LONG, "Fixing": 70, "Staged": LONG, "Pushing": 55,
            "Your call": LONG, "Held": LONG, "Behind main": 25, "Conflicts with main": 200, "Check failing": 60,
            "Chat": LONG, "Reworking": 60, "Merging": 10, "Merge refused": LONG},
    expects={"Merged": (("step", "finishing", 10), ("jira", "merge|story|asked", 10))}, truth=TRUTH)
