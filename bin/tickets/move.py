"""The one Jira write of My tickets: once PR Watch's session on a ticket runs (its start "started", by your Start or
by Plan by itself), the next check moves the ticket from To Do to In Progress (at_start()), so your team and another
PR Watch see it taken: planning is work on it too. Only a ticket Jira says is in To Do (its status category "new")
moves; to the transition whose target is named In Progress, else the first whose target is "in progress" (Jira's
status category "indeterminate"). Its words stay in the start's "moved": one move per start, none for Build it, Stop,
an ended session or a Resume of a start that moved. A Jira call that failed keeps nothing: it shows in the Errors
panel, and the next check tries again. PR Watch's own code makes the move, never a session or a prompt. Off with
Settings › Automation's In Progress when it starts (flow.moves()). A subtask of a story that is not yours (family.foreign())
never moves: its session goes on, but PR Watch writes nothing there. One line in actions.log (Activity)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import failures, family, flow, read, search, starts  # noqa: E402

DOING = "indeterminate"                                # Jira's status category of the work in progress
TARGET = "in progress"                                 # the target status preferred, by its name
FAILED = "{key}: its move to In Progress in Jira failed"   # in the Errors panel, followed by why


def issue(key: str) -> str:
    return f"/rest/api/3/issue/{key}"


def transition(listed: list) -> dict | None:
    """The transition to take of Jira's list: to In Progress by name, else the first into "in progress"."""
    into = [one for one in listed if ((one.get("to") or {}).get("statusCategory") or {}).get("key") == DOING]
    return next((one for one in into if ((one.get("to") or {}).get("name") or "").strip().lower() == TARGET),
                into[0] if into else None)


def to_in_progress(host: Host, site: str, state_dir: str, key: str) -> str:
    """Moves ticket `key` to In Progress when Jira has it in To Do: what it did, in the row's words ("Moved to In
    Progress", "Left in In Review: not To Do", "Not moved: Jira offers no move to In Progress"). jira.Failed when a
    call failed."""
    fields = (host.jira.call(site, issue(key) + "?fields=status").get("fields") or {})
    status = fields.get("status") or {}
    if (status.get("statusCategory") or {}).get("key") != search.TODO:
        return f"Left in {status.get('name') or 'its status'}: not To Do"
    chosen = transition(host.jira.call(site, issue(key) + "/transitions").get("transitions") or [])
    if not chosen:
        return "Not moved: Jira offers no move to In Progress"
    host.jira.call(site, issue(key) + "/transitions", {"transition": {"id": chosen["id"]}})
    moved = (chosen.get("to") or {}).get("name") or "In Progress"
    host.log(state_dir, f"{key}: moved to {moved} in Jira, its session started")
    return f"Moved to {moved}"


def at_start(host: Host, state_dir: str) -> None:
    """After each check: each start whose session runs and made no move yet moves its ticket (to_in_progress()), its
    words kept in its record's "moved"; a failed Jira call keeps nothing and goes to the Errors panel until a later
    check moves it. Nothing while Settings' switch is off, nor under a story someone else has."""
    config = dict(host.config(), state_dir=state_dir)
    if not flow.moves(config):
        return
    theirs = family.foreign(read.kept(state_dir))
    for story, record in starts.kept(state_dir).items():
        if record.get("state") != "started" or "moved" in record or story in theirs:
            continue
        what = FAILED.format(key=record["key"])
        try:
            moved = to_in_progress(host, read.site_of(config), state_dir, record["key"])
        except jira.Failed as failure:
            failures.failed(host, state_dir, what, failure)
            continue
        failures.worked(host, state_dir, what)
        starts.settle(state_dir, story, record, dict(record, moved=moved))   # changed meanwhile: no longer To Do
