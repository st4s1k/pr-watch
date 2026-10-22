"""Where each state of the ticket state machine is drawn (core/statedraw.py): one place per state, kept next to the
tables (states.py, prstates.py), from dev/specs/ticket-state-machine.html. A state added to a table needs its place
here; a test fails without it. SIZE is the picture's, KEY its colours' words."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.statedraw import Box, Group, Layout  # noqa: E402
from tickets import prstates, states  # noqa: E402

SIZE = (1090, 1570)
KEY = {"session": "a Claude session owns it", "app": "the app's own code, no AI", "you": "you",
       "github": "GitHub, CI, teammates", "stopped": "stopped, until you act"}
UP = 548                                               # the PR's places are the spec's, moved down to inside the step "pr"


def _pr(x, y, w, h, *notes, **flags):
    return Box(x, y + UP, w, h, notes, **flags)


SESSION = Layout(
    {"starting": Box(200, 80, 150, 56), "running": Box(470, 80, 150, 56), "stopped": Box(200, 190, 150, 56),
     "ended": Box(540, 190, 150, 56)},
    starts={"starting": (275, 52)},
    panel=(5, 5, 1080, 262, "THE STORY'S SESSION"))

STEP = Layout(
    {"read": Box(275, 358, 108, 56), "plan": Box(443, 358, 108, 56), "planned": Box(611, 358, 108, 56),
     "build": Box(779, 358, 108, 56), "test": Box(947, 358, 108, 56),
     "pr": Box(10, 600, 1062, 698, frame=True),
     "left": Box(275, 500, 170, 56),
     "finishing": Box(780, 1370, 180, 56), "done": Box(780, 1480, 180, 56, end=True), "over": Box(20, 1480, 180, 56)},
    {"WORKING": Group("WORKING", 262, 340, 800, 94, tuple(step for step in states.WORKING if step != "pr"))},
    starts={"read": (240, 386), "plan": (497, 314)},
    sides={("test", "pr"): -1, ("pr", "build"): -1, ("pr", "over"): -1},
    routes={("finishing", "over"): [(780, 1398), (150, 1398), (150, 1480)]},
    panel=(5, 285, 1080, 1280, "A TICKET'S STEPS"))

PR = Layout(
    {"In review": _pr(260, 150, 180, 56), "Fixing": _pr(520, 143, 180, 70, "fix session after 10 min"),
     "Waits for GitHub": _pr(780, 150, 180, 56), "Pushing": _pr(260, 300, 180, 56), "Staged": _pr(520, 300, 180, 56),
     "Your call": _pr(780, 300, 180, 56),
     "Behind main": _pr(260, 450, 180, 70, "rebases when it is clean"),
     "Conflicts with main": _pr(520, 450, 180, 70, "only if git can't replay it"),
     "Check failing": _pr(780, 450, 180, 70, "only if a rerun stays red"),
     "Draft": _pr(20, 143, 180, 70, "mark it ready"), "Held": _pr(20, 293, 180, 70, "a person, or unpushed work"),
     "Reworking": _pr(20, 443, 180, 70, "your change, from the chat"),
     "Chat": _pr(20, 553, 180, 100, "any state; ended: resumes", "plan changes: to Planning", "new ticket: its card"),
     "Closed": _pr(20, 673, 180, 70, "from any state, not merged", "its jobs end", dashed=True),
     "Merge refused": _pr(520, 563, 180, 70, "after one more try"),
     "Merging": _pr(780, 563, 180, 70, "holds for a chat change"),
     "Merged": _pr(780, 670, 180, 70, "from any state, on GitHub", end=True)},
    {"OPEN": Group("OPEN", 230, 110 + UP, 760, 290, prstates.OPEN)},
    routes={("In review", "Waits for GitHub"): [(350, 698), (350, 676), (870, 676), (870, 696)],
            ("Waits for GitHub", "Merging"): [(960, 726), (1030, 726), (1030, 1146), (962, 1146)],
            ("Reworking", "Pushing"): [(200, 1018), (238, 1018), (238, 893), (260, 893)],
            ("Fixing", "Pushing"): [(560, 761), (560, 828), (410, 828), (410, 848)],
            ("Pushing", "Staged"): [(330, 904), (330, 926), (610, 926), (610, 904)]},
    sides={("Reworking", "Pushing"): -1})

VIEWS = {"pr": (10, 636, 1064, 668)}                   # a part's own top and size, for the picture of that part alone

PARTS = [("session", states.SESSION, SESSION), ("step", states.STEP, STEP), ("pr", prstates.PR, PR)]
