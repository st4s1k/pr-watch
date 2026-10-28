"""The docs page of a ticket's states (docs/how-it-works/ticket-states/README.md) and its picture (states.svg), drawn
from the tables: states.SESSION and states.STEP, with the PR's states (prstates.py, kept at each check) inside the step
"pr", each state where statelayout.py puts it. page() and picture() are the two files; docs/development/draw-ticket-states.py
writes them, and a test fails when a committed file is not what they give."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import statedraw, statemachine  # noqa: E402
from tickets import statelayout  # noqa: E402

ALT = "A ticket's states: its session, each ticket's steps, and a PR's states, coloured by owner"
PAGE = "docs/how-it-works/ticket-states/README.md"
PICTURE = "docs/how-it-works/ticket-states/states.svg"
SESSIONS = (
    ("plan", "`plan-ABC-11-api`", "Reading, Planning", "Start, or the Plan switch", "the plan is written"),
    ("build", "`build-ABC-11-api` (the plan session's conversation)", "Building, Testing, Finishing",
     "Build it, or the Build switch", "Done"),
    ("review", "`review-ABC-11-api-201`", "In review", "the PR opens, or a push", "the findings are written"),
    ("fix", "`fix-ABC-11-api-201`", "Fixing", "findings or a comment, with Auto-fix", "the fixes are staged"),
    ("conflict", "`conflict-ABC-11-api-201`", "Conflicts with main",
     "a trial merge conflicts and git cannot replay it", "solved and staged, or Your call"),
    ("check", "`check-ABC-11-api-201`", "Check failing", "a required check stays red after one rerun",
     "the fix is staged, or you are told"))
PART_NAMES = {"session": "Ticket's session", "step": "Ticket's step", "pr": "PR"}
NAMES = ("A name is `<job>-<ticket>-<repo>-<pr>`. The repo is there because PR numbers repeat across repos. With no "
         "PR yet, there is no PR part; with no ticket, no ticket part (`fix-api-201`). A second session for the same "
         "job adds its round (`fix-ABC-11-api-201-2`). Ticket keys keep their case; the rest is lower case.")
RULES = ("Each automatic move names its switch, such as Plan, Build, Auto-fix or Auto-merge. With the switch off, the "
         "state waits for you.",
         "Paused, from any state, back where it was after: outside the working hours (automatic moves only), a usage "
         "limit, or the network down. A session that crashed is restarted once, then stopped. A push refused because "
         "someone pushed meanwhile goes back to In review.",
         "A state that waits for you reminds you once after 4 hours, on the card and on your phone.",
         "Chat: from any state you can write to the ticket's session. An ended session resumes in the same "
         "conversation. Its answer decides the move. Only an answer: no move. The plan changes: back to Planning. The "
         "open PR needs a change: Reworking. A new ticket is needed: a card for it.",
         "One job holds the branch at a time, in this order: conflict, rebase, fixes, check, push.")


def picture() -> str:
    """The picture, drawn from the tables and their places (statelayout.py), with its style and its key of owner colours."""
    return statedraw.svg(statelayout.PARTS, statelayout.SIZE, ALT, (780, 100, statelayout.KEY))


def _limit(minutes: int | None) -> str:
    """A state's limit in words: "55 min", "2 h" when whole hours, "none" for an end."""
    if minutes is None:
        return "none"
    return f"{minutes // 60} h" if minutes % 60 == 0 else f"{minutes} min"


def _owners() -> list:
    return ["| Part | State | Owner | Limit |", "|---|---|---|---|",
            *[f"| {PART_NAMES[part]} | {statemachine.label(table, state)} | {owner or 'nobody'} | "
              f"{_limit(table.limits.get(state))} |"
              for part, table, _ in statelayout.PARTS for state, (owner, _) in table.owners.items()]]


def page() -> str:
    """The whole page, with the picture drawn from the tables."""
    lines = [
        "# A ticket's states", "",
        "Every state a ticket can be in, who owns it, and what PR Watch does with it. Back to "
        "[How it works](../README.md) and the [README](../../../README.md).", "",
        "The picture and this page are drawn by `docs/development/draw-ticket-states.py` from the tables in "
        "`bin/tickets/states.py` and the places in `bin/tickets/statelayout.py`. A test fails when they are out of "
        "date. The states for chat and rework are drawn from a list for now: they are not kept yet. A card's **Stages** button, "
        "on its row, lights one PR's way through this picture.",
        "", "## The picture", "", f"![{ALT}](states.svg)", "",
        "## Rules on every state", "",
        "Some of these are built today. The 4-hour reminder, chat and rework, and one job at a time on the branch "
        "come in a later step.", "", *[f"- {rule}" for rule in RULES], "",
        "## Who owns each state", "", *_owners(), "",
        "## Sessions", "",
        "This is the plan. Today a ticket's session is named `plan-ABC-11-api` (`build-` for a start after Build it) and a PR's fix "
        "session `fix-ABC-11-api-201`. The conflict and failing-check passes start their own Claude "
        "sessions. Nothing else starts one. The app's own code does the rest.", "",
        "| # | Session | Name | Owns | Starts when | Ends when |", "|---|---|---|---|---|---|",
        *[f"| {number} | {job} | {name} | {owns} | {starts} | {ends} |"
          for number, (job, name, owns, starts, ends) in enumerate(SESSIONS, 1)], "", NAMES, "",
        "## What PR Watch does with it now", "",
        f"- It logs each move of a ticket's step and of a story's session in `{statemachine.LOG}`, in the state "
        "folder, one line per move.",
        "- The step words and asks of a ticket's session are decided by the table: one it has no row for is refused "
        "with one line and logged as `refused`; nothing is kept.",
        "- Start, Resume, Stop and Build it are moves by you, decided by the table: one it has no row for is refused "
        "with one line (`ABC-11's session runs: Stop it first`), nothing starts or stops, and nothing is kept. A "
        "session is kept under its own ticket's key, a subtask's too.",
        "- The other moves are still only logged: one the table has no row for is logged as `would refuse`, and kept.",
        "- Your answer is a message, not a move: it is refused with \"This ticket changed: reload\" when the ticket "
        "moved since the page showed it. So is a click that read an old version.",
        "- When two parts disagree about who owns the next step of a PR, you get one error in Errors, with "
        "the source `state machine`. It clears when the parts agree.",
        f"- A line reads `<time> [would refuse |refused ]<table> <key>: <from> → <to> by <who> v<n>[ · why]`. A "
        "why that names another ticket or PR names it in full (`shop#109 merged`, `ABC-11`).",
        "- Six more tables log their moves the same way: `stack` (a PR built on another, after the one below "
        "merged or moved), `review` (a review of one head) and `pass` (a short pass in the review queue), `finding` "
        "(your session and the review settling one finding), `jira` (a Jira move reached or asked of you) and "
        "`question` (a session's question on a ticket).",
        "- Every state but an end has a time limit (`limits`, in minutes): about three times its usual time in the log, "
        "12 hours where it waits on a person. `expects` names a move another table must make: a table, a state, "
        "minutes. PR Watch only keeps them; a watch that reads the log and the tables "
        "says what moved wrong, stayed too long or missed its next step.",
        "- `pr-watch-ctl.sh states --json` prints every table with its limits and next steps, and the log's path.",
        ""]
    return "\n".join(lines)
