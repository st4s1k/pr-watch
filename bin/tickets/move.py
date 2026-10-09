"""The one Jira write of My tickets: when the build of a ticket starts (Build it), PR Watch moves it from To Do to In
Progress, so your team and another PR Watch see it taken. Only a ticket Jira says is in To Do (its status category
"new") moves; to the transition whose target is named In Progress, else the first whose target is "in progress"
(Jira's status category "indeterminate"). One line in actions.log (Activity)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import search  # noqa: E402

DOING = "indeterminate"                                # Jira's status category of the work in progress
TARGET = "in progress"                                 # the target status preferred, by its name


def issue(key: str) -> str:
    return f"/rest/api/3/issue/{key}"


def transition(listed: list) -> dict | None:
    """The transition to take of Jira's list: to In Progress by name, else the first into "in progress"."""
    into = [one for one in listed if ((one.get("to") or {}).get("statusCategory") or {}).get("key") == DOING]
    return next((one for one in into if ((one.get("to") or {}).get("name") or "").strip().lower() == TARGET),
                into[0] if into else None)


def to_in_progress(host: Host, site: str, state_dir: str, key: str) -> str:
    """Moves ticket `key` to In Progress when Jira has it in To Do: what it did, in the row's words ("Moved to In
    Progress", "Left in In Review: not To Do", "Not moved: Jira did not answer"). Never raises."""
    try:
        fields = (host.jira.call(site, issue(key) + "?fields=status").get("fields") or {})
        status = fields.get("status") or {}
        if (status.get("statusCategory") or {}).get("key") != search.TODO:
            return f"Left in {status.get('name') or 'its status'}: not To Do"
        chosen = transition(host.jira.call(site, issue(key) + "/transitions").get("transitions") or [])
        if not chosen:
            return "Not moved: Jira offers no move to In Progress"
        host.jira.call(site, issue(key) + "/transitions", {"transition": {"id": chosen["id"]}})
    except jira.Failed as failure:
        return f"Not moved: {log.one_line(failure, 120)}"
    moved = (chosen.get("to") or {}).get("name") or "In Progress"
    host.log(state_dir, f"{key}: moved to {moved} in Jira, its build started")
    return f"Moved to {moved}"
