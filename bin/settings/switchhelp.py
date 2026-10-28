"""What each switch of the dashboard and the menu-bar panel does, for the "?" after its name: what on gives, what off
means, and its default, in that order (DECISIONS: "Every option says what it gives and when you need it, first").
One row per switch; dashboard/pages.py puts words() into the page, ui/switchhelp/ shows it on hover, focus or a tap.
Settings keeps its own help line under each field and shows no circle.

A row's default is a config key read from config.json's defaults (defaults.py), so the words follow a changed
default, or True/False for a switch kept outside them: a repo's two switches are on unless turned off there
(switches.py), a PR's own Auto-fix and Auto-push start off, on at first sight for a PR of a Fully automatic ticket (Start's dialog,
bin/tickets/ticketauto.py), Merge off (bin/automerge/: its defaults are its own), and My tickets' three off
(bin/tickets/flow.py).

The maintainer: "tooltip question circles near the toggles explaining what they do".
"""
from __future__ import annotations

import sys
from typing import Any, Dict, Union

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settings.defaults import AUTO_DEFAULTS, DEFAULTS  # noqa: E402

# (id the page asks for, the switch's name, its default: a config key or True/False, on, off)
SWITCHES = (
    ("auto_review", "Automatic review", "auto_review.enabled",
     "Claude reviews new PRs and new pushes by itself, in the repos whose own Auto review is on: its comments on "
     "others' PRs go to GitHub, your own PRs get a private review on My PRs. It uses your Claude plan.",
     "PRs are reviewed only when you ask: no review starts by itself (no usage), and Review now still runs one. A rule "
     "in Settings that gives Full review or Comments only still starts its PRs. A review already running finishes."),
    ("notifications", "Notifications", "notifications",
     "A macOS notification for each new PR event and each error.",
     "None, but a critical error still notifies."),
    ("working_hours", "Working hours", "working_hours.on",
     "Inside the hours it checks at your interval and reviews start; outside, checks slow down, notifications stop "
     "and reviews wait for the morning.",
     "It works the same at any hour."),
    ("auto_rebase", "Auto-rebase", "auto_rebase.on",
     "A PR of yours that falls behind main is rebased on it and pushed by itself, at each check. Each push reruns CI "
     "and may drop approvals.",
     "Nothing is rebased by itself; Rebase now on a card still does it once."),
    ("mine_review", "Auto review for My PRs", "auto_review.mine.on",
     "Each PR of yours gets its private review by itself: a new PR, a push, an edit of its title or description, "
     "while Automatic review is on.",
     "None starts by itself and the ones in the queue leave it; Review now on a card still runs one."),
    ("auto_fix", "Enable Auto-fix", "auto_fix.on",
     "Each of your PRs gets its own Auto-fix switch, off for a new PR unless its ticket was started Fully automatic.",
     "No Auto-fix switches, and nothing goes to your sessions by itself; on again, each PR's is as you left it."),
    ("auto_push", "Enable Auto-push", "auto_push.on",
     "Each of your PRs gets its own Auto-push switch, greyed while its Auto-fix is off.",
     "No Auto-push switches, and the settled fixes stay staged for your push; on again, each PR's is as you left it."),
    ("auto_merge", "Merge", False,
     "Each PR of yours into main is merged by itself at a check, once it is approved, every check is green and nothing "
     "is open on its card (findings, comments, your calls). A PR into another branch is never merged.",
     "Nothing is merged by itself; you merge on GitHub."),
    ("repo_auto_review", "Auto review for this repo", True,
     "Automatic review reviews this repo's PRs by itself, while Automatic review is on.",
     "This repo's PRs are reviewed only when you ask: Review now still starts one. A rule you write on this repo wins "
     "over its switch."),
    ("pr_auto_fix", "Auto-fix for this PR", False,
     "The PR's ticket's Claude session is told each open finding and fixes it in your checkout: it runs the "
     "tests and stages the change; with Auto-push on, PR Watch pushes it once all is settled.",
     "Nothing is sent by itself; Send to my session still tells the session, which asks you before it changes anything. "
     "On by itself for a fully automatic ticket's PRs."),
    ("pr_auto_push", "Auto-push for this PR", False,
     "Once all is settled and the session said its fixes are staged, PR Watch pushes them in the PR's one commit, "
     "then posts the session's replies to the comments fixed.",
     "The settled fixes stay staged for your push. On by itself for a fully automatic ticket's PRs."),
    ("ticket_plan", "My tickets' Plan", False,
     "PR Watch plans each To Do ticket of your active sprints that nobody is on and nothing blocks, inside the "
     "working hours. It uses your Claude plan.",
     "Only Start plans a ticket."),
    ("ticket_build", "My tickets' Build", False,
     "A plan that is ready is built without your Build it, whatever its points, inside the working hours. A "
     "ticket you claimed waits for you.",
     "The row waits for your Build it."),
    ("ticket_full", "My tickets' Fully automatic", False,
     "The tickets PR Watch starts get Auto-fix and Auto-push on their PRs, and a fix session, from the first push.",
     "Their PRs wait for you in My PRs. A ticket's own Flow switch wins over this one."),
    ("ticket_card_full", "A ticket's Fully automatic", False,
     "The ticket's PRs get Auto-fix and Auto-push on, and a fix session, from the first push.",
     "Follows the switch at the top of My tickets until you set it here."),
)


def default_of(default: Union[str, bool]) -> bool:
    """A row's default as True or False: a config key ("auto_review.enabled") read from config.json's defaults, or
    the row's own value."""
    if isinstance(default, bool):
        return default
    value: Any = dict(DEFAULTS, auto_review=AUTO_DEFAULTS)
    for part in default.split("."):
        value = value[part]
    return value is True


def text(on: str, off: str, default: Union[str, bool]) -> str:
    """The tooltip's three lines."""
    return f"On: {on}\nOff: {off}\n{'On' if default_of(default) else 'Off'} by default."


def words() -> Dict[str, Dict[str, str]]:
    """{id: {"name", "text"}} for the page: every switch's name and its tooltip."""
    return {key: {"name": name, "text": text(on, off, default)} for key, name, default, on, off in SWITCHES}
