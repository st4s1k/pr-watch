"""Before the push, whether the ticket is still yours: PR Watch's session on it pushes nothing for a ticket that left
you since it started. Left: reassigned (or unassigned), moved to Done, or out of the active sprint it was in at its
start (starts.py's "sprint"). Jira is asked then, the ticket and who you are: two reads. A Jira that does not answer,
or no login: the kept read decides, so a ticket it no longer has, or has Done, is left. A ticket that left you
keeps why in its folder (work.stop()), the row says it, and actions.log has one line; its branch, worktree and plan
stay."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import fields, keys, move, read, search, starts, work  # noqa: E402

ME = "/rest/api/3/myself"
GONE = "no longer among your open tickets"            # what the kept read says of a ticket it lost


class Left(Exception):
    """The ticket left you: PR Watch's session on it stops before the push. `why`: in the row's words."""

    def __init__(self, key: str, why: str):
        super().__init__(f"{key}: {why}")
        self.key, self.why = key, why


def out_of(record: dict, sprint: dict | None) -> str:
    """"out of Sprint 42" when the ticket was in that active sprint at its start and is in no active one now."""
    if record.get("sprint") and (not sprint or sprint.get("state") != "active"):
        return f"out of {record['sprint']}"
    return ""


def moved(status: str | None) -> str:
    """"moved to Done", by the status's name."""
    return f"moved to {status or 'Done'}"


def said(issue: dict, me: str | None, sprint_id: str | None, record: dict) -> str:
    """Why the ticket left you, from Jira's fields of it (assignee, status, the sprint field) and your account id;
    "" while it is yours."""
    assignee = issue.get("assignee") or {}
    if me and assignee.get("accountId") != me:
        return f"reassigned to {assignee['displayName']}" if assignee.get("displayName") else \
            "reassigned" if assignee else "unassigned"
    if search.category(issue) == search.DONE:
        return moved((issue.get("status") or {}).get("name"))
    return out_of(record, search.sprint(issue.get(sprint_id))) if sprint_id else ""


def from_kept(state_dir: str, key: str, record: dict) -> str:
    """Why, from the kept read, when Jira cannot be asked: "" when that read failed or is none."""
    kept = read.kept(state_dir)
    if kept.get("failedAt") or not kept.get("at"):
        return ""
    row = next((one for one in kept.get("rows") or [] if one.get("key") == key), None)
    if not row:
        return GONE
    if search.done(row):
        return moved(row.get("status"))
    return out_of(record, row.get("sprint")) if kept.get("sprints") else ""


def why(host: Host, config: dict, state_dir: str, key: str, record: dict) -> str:
    """Why ticket `key` left you, "" while it is yours. record: PR Watch's start on it (starts.py), {} for none."""
    site = read.site_of(config)
    try:
        if not read.signed(host, config):
            return from_kept(state_dir, key, record)
        ids = fields.ids(host, site, state_dir)
        wanted = ",".join(["assignee", "status", *([ids["sprint"]] if ids.get("sprint") else [])])
        issue = host.jira.call(site, f"{move.issue(key)}?fields={wanted}").get("fields") or {}
        me = host.jira.call(site, ME).get("accountId")
    except Exception:                                     # Jira down, the login refused, a full disk: the kept read
        return from_kept(state_dir, key, record)
    return said(issue, me, ids.get("sprint"), record)


def check(host: Host, state_dir: str, key: str) -> None:
    """Raises Left when ticket `key` left you, its why kept first; nothing while it is yours. ValueError for a key
    that is no Jira key."""
    keys.checked(key)
    _, record = starts.of(state_dir, key, read.story_of(state_dir, key))
    found = why(host, dict(host.config(), state_dir=state_dir), state_dir, key, record or {})
    if not found:
        return
    work.stop(state_dir, key, found, host.clock())
    host.log(state_dir, f"{key}: PR Watch's session stopped before the push: {found}. Its branch, worktree and plan "
                        "stay")
    raise Left(key, found)
