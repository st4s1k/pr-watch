"""My tickets' flow: Plan, Build and Ready run by themselves, each while its switch is on (all off by default), in
config.json's block "tickets". Plan (`auto_plan`): PR Watch plans each To Do ticket of your active sprints that nobody
is on and nothing blocks (autoplan.py). Build (`auto_build`): a plan that is ready is built without your Build it, for
a ticket of up to `build_max_points` points (autobuild.py). Ready (`auto_ready`): a draft PR is marked ready once it
is into main with its checks passed and My PRs' private review leaves nothing open (autoready.py). `at_once`, 1 to
4: how many of PR Watch's sessions on your tickets may plan or build at once. Each runs inside the working hours
only: it is automatic work. In Progress when it starts (`in_progress_at_start`, on by default): once a start's
session runs, the next check moves its ticket from To Do to In Progress (move.at_start(), moves()). Testing statuses
(`testing_statuses`, none by default): the names, split by commas, of statuses that count as testing besides those
with "test" or "QA" in their name (testing.py).
The switches are the stepper at the top of My tickets (switches(); bin/settings/switches.py flips them), the two
numbers and In Progress when it starts are in Settings › Tickets (RULES). What the plugin cannot read itself comes
from the top (Facts)."""
from __future__ import annotations

import sys
from typing import Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

BLOCK = "tickets"                                      # its block of config.json
MOVE = "in_progress_at_start"                         # Settings › Tickets' In Progress when it starts
DEFAULTS = {"auto_plan": False, "auto_build": False, "auto_ready": False, "build_max_points": 3, "at_once": 1,
            MOVE: True, "testing_statuses": ""}
PLAN, BUILD, READY = "auto_plan", "auto_build", "auto_ready"   # its switches
AT_ONCE = (1, 4)                                       # Sessions at once: the fewest and the most
NAMES = {"plan": PLAN, "build": BUILD, "ready": READY}   # the page's names of the switches, in the flow's order
# Settings › Tickets' two numbers, checked as you type and by Save (bin/settings/ fields.py's rules)
RULES = {f"{BLOCK}.build_max_points": {"least": 0, "rule": "a whole number of 0 or more"},
         f"{BLOCK}.at_once": {"least": AT_ONCE[0], "most": AT_ONCE[1],
                              "rule": f"a whole number from {AT_ONCE[0]} to {AT_ONCE[1]}"}}


class Facts(Protocol):
    """What the flow asks the top (bin/ticketflow.py), outside this plugin."""

    def working(self, config: dict) -> bool:
        """True inside the working hours now (always, while they are off)."""
        ...

    def waits_for(self, config: dict, pr: dict) -> str:
        """What your PR ({repo, number}) waits for before Ready, in a card's words ("waits for 2 open findings"); ""
        once My PRs' private review has read its head and leaves nothing open."""
        ...


def block(config: dict) -> dict:
    found = config.get(BLOCK)
    return found if isinstance(found, dict) else {}


def on(config: dict, switch: str) -> bool:
    """One of PLAN, BUILD, READY: on only when config.json says so."""
    return block(config).get(switch) is True


def moves(config: dict) -> bool:
    """In Progress when it starts: on unless config.json says false."""
    return block(config).get(MOVE) is not False


def switches(config: dict) -> dict:
    """{"plan", "build", "ready"}: each switch on or off, as the tab's flow draws them."""
    return {name: on(config, switch) for name, switch in NAMES.items()}


def number(value: object) -> float | None:
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def at_once(config: dict) -> int:
    """Sessions at once, 1 to 4: a value that is no number is the default, one out of range the nearest end."""
    given = number(block(config).get("at_once"))
    return min(max(int(given), AT_ONCE[0]), AT_ONCE[1]) if given is not None else DEFAULTS["at_once"]


def max_points(config: dict) -> float:
    """The most points a ticket Build builds by itself may have: a value that is no number, or below 0, is the
    default."""
    given = number(block(config).get("build_max_points"))
    return given if given is not None and given >= 0 else DEFAULTS["build_max_points"]
