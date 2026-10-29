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
     "left": Box(275, 500, 170, 56), "waits": Box(620, 530, 210, 56),
     "finishing": Box(780, 1370, 180, 56), "done": Box(780, 1480, 180, 56, end=True), "over": Box(20, 1480, 180, 56)},
    {"WORKING": Group("WORKING", 262, 340, 800, 94, tuple(step for step in states.WORKING if step != "pr"))},
    starts={"read": (240, 386), "plan": (497, 314)},
    sides={("test", "pr"): -1, ("pr", "build"): -1, ("pr", "over"): -1},
    routes={("finishing", "over"): [(780, 1398), (150, 1398), (150, 1480)],
            ("pr", "done"): [(1040, 1298), (1040, 1508), (960, 1508)]},
    panel=(5, 285, 1080, 1280, "A TICKET'S STEPS"))

TICKET = Layout(                                       # the ticket's steps alone, for a ticket's own map (statemap.ticket)
    {"read": Box(40, 78, 108, 56), "plan": Box(208, 78, 108, 56), "planned": Box(376, 78, 108, 56),
     "build": Box(544, 78, 108, 56), "test": Box(732, 78, 108, 56), "pr": Box(1070, 78, 108, 56),
     "left": Box(40, 220, 170, 56), "waits": Box(240, 330, 210, 56), "finishing": Box(900, 220, 150, 56), "over": Box(600, 330, 150, 56),
     "done": Box(1000, 330, 190, 56, end=True)},
    {"WORKING": Group("WORKING", 20, 60, 1170, 94, states.WORKING)},
    starts={"read": (10, 106), "plan": (262, 34)},
    routes={("pr", "build"): [(1124, 78), (1124, 40), (598, 40), (598, 78)]},
    sides=STEP.sides)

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
    routes={("Draft", "Waits for GitHub"): [(110, 691), (110, 634), (940, 634), (940, 698)],
            ("In review", "Waits for GitHub"): [(350, 698), (350, 676), (870, 676), (870, 696)],
            ("Waits for GitHub", "In review"): [(910, 698), (910, 650), (410, 650), (410, 696)],
            ("Fixing", "Waits for GitHub"): [(640, 761), (640, 786), (870, 786), (870, 754)],
            ("In review", "Pushing"): [(260, 728), (240, 728), (240, 872), (260, 872)],
            ("Staged", "In review"): [(600, 848), (600, 780), (312, 780), (312, 756)],
            ("Your call", "In review"): [(830, 848), (830, 826), (280, 826), (280, 756)],
            ("Waits for GitHub", "Merging"): [(960, 726), (1030, 726), (1030, 1146), (962, 1146)],
            ("Reworking", "Pushing"): [(200, 1018), (238, 1018), (238, 893), (260, 893)],
            ("Fixing", "Pushing"): [(560, 761), (560, 828), (410, 828), (410, 848)],
            ("Pushing", "Waits for GitHub"): [(380, 848), (380, 812), (930, 812), (930, 754)],
            ("Pushing", "Fixing"): [(266, 848), (266, 794), (530, 794), (530, 761)],
            ("Held", "Behind main"): [(70, 911), (70, 976), (285, 976), (285, 998)],
            ("Held", "Conflicts with main"): [(100, 911), (100, 984), (560, 984), (560, 998)],
            ("Held", "Check failing"): [(130, 911), (130, 992), (820, 992), (820, 998)],
            ("Behind main", "Held"): [(300, 1068), (300, 1076), (245, 1076), (245, 896), (200, 896)],
            ("Conflicts with main", "Held"): [(600, 1068), (600, 1092), (251, 1092), (251, 862), (200, 862)],
            ("Check failing", "Held"): [(900, 1068), (900, 1104), (257, 1104), (257, 852), (200, 852)],
            ("Pushing", "Staged"): [(330, 904), (330, 926), (610, 926), (610, 904)],
            ("Staged", "Pushing"): [(540, 904), (540, 960), (300, 960), (300, 904)]},
    sides={("Reworking", "Pushing"): -1, ("Pushing", "In review"): 1, ("In review", "Pushing"): 1})

VIEWS = {"pr": (10, 612, 1064, 692), "step": (0, 0, 1290, 430)}   # a part's own top and size, for its picture alone
ALONE = {"step": [("step", states.STEP, TICKET)]}      # a part's own layout, where the picture of it alone is not the big one's

PARTS = [("session", states.SESSION, SESSION), ("step", states.STEP, STEP), ("pr", prstates.PR, PR)]
