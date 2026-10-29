"""Before the push, whether the ticket is still yours: PR Watch's session on it pushes nothing for a ticket that left
you since it started. Left: reassigned (or unassigned), moved to Done, or out of the active sprint it was in at its
start (starts.py's "sprint"). A subtask that was not yours when its story's session began on it (starts.py's
"theirs": its infra owner keeps it, say) is not reassigned: its story's assignee is asked instead, so it is left once
the story left you, Done or out of its sprint as any. One in a testing status (testing.py), whoever has it, is still
yours, not reassigned: the maintainer, 2026-10-15, "it may be assigned to a tester, but it is still my
responsibility". Jira is asked then, the ticket (with its story, for one of
"theirs") and who you are: two reads. A Jira that does not answer, or no login: the kept read decides, so a ticket it
no longer has (for one of "theirs": its story), or has Done, is left. A ticket that left you
keeps why in its folder (work.stop()), the row says it, and actions.log has one line; its branch, worktree and plan
stay."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, keys, move, read, search, starts, testing, work  # noqa: E402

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


def not_yours(state_dir: str, subtasks: list) -> list | None:
    """The keys in `subtasks` that are not yours now, by the kept read (starts.py's "theirs", at a story's start);
    None when that read failed or is none: it tells nothing."""
    kept = read.kept(state_dir)
    if kept.get("failedAt") or not kept.get("at"):
        return None
    yours = {row.get("key") for row in kept.get("rows") or []}
    return [key for key in subtasks if key not in yours]


def theirs_of(state_dir: str, key: str, story: str | None) -> str | None:
    """The story of ticket `key` when its session is the story's and `key` was not yours at its start (its
    "theirs"), else None."""
    held, record = starts.holding(state_dir, key, story)
    return held if held != key and key in ((record or {}).get("theirs") or []) else None


def said(issue: dict, me: str | None, sprint_id: str | None, record: dict, story: dict | None = None,
         config: dict | None = None) -> str:
    """Why the ticket left you, from Jira's fields of it (assignee, status, the sprint field) and your account id;
    "" while it is yours. story: its story's fields, for a ticket that was not yours at the start (theirs_of()):
    the story's assignee is the one asked. One in a testing status (testing.named(), by `config`) is not
    reassigned."""
    asked = issue if story is None else story
    assignee = asked.get("assignee") or {}
    tested = testing.named((asked.get("status") or {}).get("name"), config or {})
    if me and assignee.get("accountId") != me and not tested:
        return f"reassigned to {assignee['displayName']}" if assignee.get("displayName") else \
            "reassigned" if assignee else "unassigned"
    if search.category(issue) == search.DONE:
        return moved((issue.get("status") or {}).get("name"))
    return out_of(record, search.sprint(issue.get(sprint_id))) if sprint_id else ""


def from_kept(state_dir: str, key: str, record: dict, story: str | None = None) -> str:
    """Why, from the kept read, when Jira cannot be asked: "" when that read failed or is none. story: its story, for a
    ticket that was not yours at the start (theirs_of()): left once the story is not among yours; its own row, from
    the family read, says Done or its sprint when it has one."""
    kept = read.kept(state_dir)
    if kept.get("failedAt") or not kept.get("at"):
        return ""
    rows = kept.get("rows") or []
    if story and not any(one.get("key") == story for one in rows):
        return GONE
    row = next((one for one in [*rows, *((kept.get("family") or []) if story else [])] if one.get("key") == key), None)
    if not row:
        return "" if story else GONE
    if search.done(row):
        return moved(row.get("status"))
    return out_of(record, row.get("sprint")) if kept.get("sprints") else ""


def asked(host: Host, site: str, wanted: list, key: str, story: str | None) -> tuple:
    """(fields of ticket `key`, fields of its `story` or None for none asked): one read, the story's only when
    asked."""
    if not story:
        return host.jira.call(site, f"{move.issue(key)}?fields={','.join(wanted)}").get("fields") or {}, None
    found = host.jira.call(site, search.SEARCH, {"jql": f"key in ({key}, {keys.checked(story)})", "fields": wanted})
    by_key = {one.get("key"): one.get("fields") or {} for one in found.get("issues") or []}
    return by_key.get(key) or {}, by_key.get(story) or {}


def why(host: Host, config: dict, state_dir: str, key: str, record: dict, story: str | None = None) -> str:
    """Why ticket `key` left you, "" while it is yours. record: PR Watch's start on it (starts.py), {} for none.
    story: its story, for a ticket that was not yours at the start (theirs_of())."""
    site = read.site_of(config)
    try:
        if not read.signed(host, config):
            return from_kept(state_dir, key, record, story)
        ids = fields.ids(host, site, state_dir)
        issue, its_story = asked(host, site, ["assignee", "status", *([ids["sprint"]] if ids.get("sprint") else [])],
                                 key, story)
        me = jira.me(site, host.jira).get("accountId")
    except Exception:                                     # Jira down, the login refused, a full disk: the kept read
        return from_kept(state_dir, key, record, story)
    return said(issue, me, ids.get("sprint"), record, its_story, config)


def check(host: Host, state_dir: str, key: str) -> None:
    """Raises Left when ticket `key` left you, its why kept first; nothing while it is yours. ValueError for a key
    that is no Jira key."""
    keys.checked(key)
    story = read.story_of(state_dir, key)
    _, record = starts.of(state_dir, key, story)
    found = why(host, dict(host.config(), state_dir=state_dir), state_dir, key, record or {},
                theirs_of(state_dir, key, story))
    if not found:
        return
    work.stop(state_dir, key, found, host.clock())
    host.log(state_dir, f"{key}: PR Watch's session stopped before the push: {found}. Its branch, worktree and plan "
                        "stay")
    raise Left(key, found)
