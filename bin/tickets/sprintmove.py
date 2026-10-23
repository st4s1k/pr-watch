"""Start on a ticket of a future sprint moves it into the active sprint of the same board (the maintainer, 2026-10-23),
so Plan, which takes only tickets of an active sprint, and the sprint heading agree. Made by PR Watch's own code, with
Jira's Agile API: the board from the ticket's sprint, that board's active sprint, then the ticket added to it. A subtask
moves its story. No active sprint on that board: no move. A failed call raises jira.Failed: the caller reports it and
goes on; the next check tries again (move.follow())."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import failures, read, search  # noqa: E402

AGILE = "/rest/agile/1.0"
FAILED = "{key}: its move into the active sprint failed"   # in the Errors panel, followed by why


def target(row: dict, rows: list) -> dict:
    """The row that moves: a subtask's story (its own row when the read has none), else the ticket."""
    story = search.story(row)
    return next((one for one in rows if one.get("key") == story), None) or row if story else row


def into_active(host: Host, site: str, row: dict, rows: list) -> None:
    """Moves `row` (or its story) into its board's active sprint when its sprint is a future one; no call otherwise.
    jira.Failed when a call failed."""
    moving = target(row, rows)
    sprint = moving.get("sprint") or {}
    if sprint.get("state") != "future" or not sprint.get("id"):
        return
    board = host.jira.call(site, f"{AGILE}/sprint/{sprint['id']}").get("originBoardId")
    if not board:
        return
    active = host.jira.call(site, f"{AGILE}/board/{board}/sprint?state=active").get("values") or []
    if active:
        host.jira.call(site, f"{AGILE}/sprint/{active[0]['id']}/issue", {"issues": [moving["key"]]})


def attempt(host: Host, config: dict, state_dir: str, row: dict, rows: list) -> None:
    """into_active() for Start and for each check after it: a failed call is in Errors and does not hold the start;
    a call that works takes its failure away."""
    what = FAILED.format(key=row["key"])
    try:
        into_active(host, read.site_of(config), row, rows)
    except jira.Failed as failure:
        failures.failed(host, state_dir, what, failure)
    else:
        failures.worked(host, state_dir, what)
