"""My tickets' flow: Plan and Build run by themselves, each while its switch is on (both off by default), in
config.json's block "tickets". Plan (`auto_plan`): PR Watch plans each To Do ticket of your active sprints that nobody
is on and nothing blocks (autoplan.py). Build (`auto_build`): every plan that is ready is built without your Build it,
whatever its points (autobuild.py). Fully automatic (`auto_full`, off): every ticket's default for Auto-fix and
Auto-push on the PRs of the tickets PR Watch starts; a ticket's own choice wins (automode.py). `at_once`, 1 to 4: how many of PR Watch's sessions on your tickets may plan or build at once. Each runs inside the working hours
only: it is automatic work. Jira moves (`jira_moves`, jiramoves.py): each point of a ticket's work and the Jira
status it moves the ticket to, by itself or asked first (move.py). Testing statuses (`testing_statuses`, none by
default): the names, split by commas, of statuses that count as testing besides those with "test" or "QA" in their
name (testing.py). Ask for reviewers (`ask_reviewers`, on by default): at the check
after the session's PR is first seen, a PR GitHub requested nobody on gets one recent reviewer of its repo
(reviewers.py, bin/reviewask/). Finish in Jira (`finish_in_jira`, on by default): after the session's PR merges, the
session finishes the delivery in Jira (finish.py). The PR opens ready for review; a draft of the session's is marked ready at the next check (reviewers.py). An old config's
`auto_ready` is read as nothing and drops at the next save.
The switches are the stepper at the top of My tickets (switches(); bin/settings/switches.py flips them) and, with
Ask for reviewers, in Settings › Automation; Sessions at once is in Settings › Tickets
(RULES). What the plugin cannot
read itself comes from the top (Facts)."""
from __future__ import annotations

import sys
from typing import Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

BLOCK = "tickets"                                      # its block of config.json
ASK = "ask_reviewers"                                  # Settings › Automation's Ask for reviewers
FINISH = "finish_in_jira"                              # Settings › Automation's Finish in Jira
REMIND = "remind_hours"                                # Settings › Tickets' hours a state waits before it reminds
DEFAULTS = {"auto_plan": False, "auto_build": False, "auto_full": False, "at_once": 1, "testing_statuses": "", ASK: True, FINISH: True,
            REMIND: 4}
PLAN, BUILD, FULL = "auto_plan", "auto_build", "auto_full"   # its switches
REMIND_HOURS = (1, 168)                                # the fewest and the most
AT_ONCE = (1, 4)                                       # Sessions at once: the fewest and the most
NAMES = {"plan": PLAN, "build": BUILD, "full": FULL}   # the page's names of the switches, in the flow's order
# Settings › Tickets' number, checked as you type and by Save (bin/settings/ fields.py's rules)
RULES = {f"{BLOCK}.at_once": {"least": AT_ONCE[0], "most": AT_ONCE[1],
                              "rule": f"a whole number from {AT_ONCE[0]} to {AT_ONCE[1]}"},
         f"{BLOCK}.{REMIND}": {"least": REMIND_HOURS[0], "most": REMIND_HOURS[1],
                               "rule": f"a whole number from {REMIND_HOURS[0]} to {REMIND_HOURS[1]}"}}


class Facts(Protocol):
    """What the flow asks the top (bin/tickets/ticketflow.py), outside this plugin."""

    def working(self, config: dict) -> bool:
        """True inside the working hours now (always, while they are off)."""
        ...


def block(config: dict) -> dict:
    found = config.get(BLOCK)
    return found if isinstance(found, dict) else {}


def on(config: dict, switch: str) -> bool:
    """One of PLAN, BUILD, FULL: on only when config.json says so."""
    return block(config).get(switch) is True


def asks(config: dict) -> bool:
    """Ask for reviewers: on unless config.json says false."""
    return block(config).get(ASK) is not False


def finishes(config: dict) -> bool:
    """Finish in Jira: after its PR merges, the session writes the QA note (finish.py); on unless
    config.json says false."""
    return block(config).get(FINISH) is not False


def switches(config: dict) -> dict:
    """{"plan", "build", "full"}: each switch on or off, as the tab's flow draws them."""
    return {name: on(config, switch) for name, switch in NAMES.items()}


def number(value: object) -> float | None:
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def at_once(config: dict) -> int:
    """Sessions at once, 1 to 4: a value that is no number is the default, one out of range the nearest end."""
    given = number(block(config).get("at_once"))
    return min(max(int(given), AT_ONCE[0]), AT_ONCE[1]) if given is not None else DEFAULTS["at_once"]
