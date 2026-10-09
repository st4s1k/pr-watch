"""Your Jira tickets: the issues assigned to you and not done, in Jira's rank, read through /rest/api/3/search/jql (the
old /search is retired) page by page with its nextPageToken: every one, cut only at a hard limit of PAGES pages. Each
issue becomes one row of facts (row()); the tab's words are view.py's."""
from __future__ import annotations

import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402

JQL = "assignee = currentUser() AND statusCategory != Done ORDER BY Rank ASC"
SEARCH = "/rest/api/3/search/jql"
PAGE = 100                                             # issues per page: Jira's most
PAGES = 50                                             # 5,000 tickets: a hard limit, never one person's work
BASE = ("summary", "status", "issuetype", "priority", "parent", "issuelinks")
BLOCKED_BY = "is blocked by"                           # Jira's Blocks link, read from the blocked ticket
DONE = "done"                                          # a status category: the work is over
TODO = "new"                                           # a status category: not started (To Do)


def issues(host: Host, site: str, ids: dict) -> list:
    """Every issue of yours not done, in rank order, with the fields a row needs. Raises core/jira.py's Failed."""
    wanted = list(BASE) + ([ids["sprint"]] if ids.get("sprint") else []) + list(ids.get("points") or [])
    found, token = [], None
    for _ in range(PAGES):
        body = dict({"jql": JQL, "fields": wanted, "maxResults": PAGE}, **({"nextPageToken": token} if token else {}))
        page = host.jira.call(site, SEARCH, body)
        found += page.get("issues") or []
        token = page.get("nextPageToken")
        if page.get("isLast") or not token:
            break
    return found


def points(fields: dict, ids: list) -> float | None:
    """The story points: the first points field with a number, else None."""
    return next((fields[one] for one in ids if isinstance(fields.get(one), (int, float))
                 and not isinstance(fields.get(one), bool)), None)


def moment(text: object) -> datetime | None:
    """A sprint's date as Jira gives it ("2026-10-14T15:00:00.000Z"), or None for none or one that does not read."""
    try:
        found = datetime.fromisoformat(str(text).replace("Z", "+00:00"))
    except ValueError:
        return None
    return found if found.tzinfo else found.replace(tzinfo=timezone.utc)


def soonest(one: dict, by: str) -> tuple:
    """A sprint's place among its kind: by its date `by` (none: last), then its id."""
    return moment(one.get(by)) or datetime.max.replace(tzinfo=timezone.utc), one.get("id") or 0


def sprint(values: list | None) -> dict | None:
    """The sprint a ticket counts in: an active one (the one that ends first), else the next future one; a closed one
    does not count, so a ticket only in closed sprints has none. {"id", "name", "state", "end"} or None."""
    listed = [one for one in values or [] if isinstance(one, dict)]
    for state, by in (("active", "endDate"), ("future", "startDate")):
        found = sorted((one for one in listed if one.get("state") == state), key=lambda one: soonest(one, by))
        if found:
            return {"id": found[0].get("id"), "name": found[0].get("name") or "", "state": state,
                    "end": found[0].get("endDate")}
    return None


def category(fields: dict) -> str:
    """A ticket's status category, Jira's key for it: new, indeterminate or done; "" for none."""
    return ((fields.get("status") or {}).get("statusCategory") or {}).get("key") or ""


def blocked_by(links: list) -> list:
    """The keys of the tickets not done that block this one."""
    return [link["inwardIssue"].get("key") for link in links
            if ((link.get("type") or {}).get("inward") or "").lower() == BLOCKED_BY and link.get("inwardIssue")
            and category(link["inwardIssue"].get("fields") or {}) != DONE]


def row(issue: dict, site: str, ids: dict) -> dict:
    """One ticket's facts: {key, title, url, status, category (Jira's status category: new, indeterminate), type,
    subtask (its type is a subtask's), priority, parent ({key, title} or None), points (or None), sprint (sprint()),
    blockedBy}."""
    fields, key = issue.get("fields") or {}, issue["key"]
    status, parent = fields.get("status") or {}, fields.get("parent")
    return {"key": key, "title": fields.get("summary") or "", "url": f"{site}/browse/{key}",
            "status": status.get("name") or "", "category": category(fields),
            "type": (fields.get("issuetype") or {}).get("name") or "",
            "subtask": bool((fields.get("issuetype") or {}).get("subtask")),
            "priority": (fields.get("priority") or {}).get("name") or "",
            "parent": {"key": parent.get("key") or "", "title": (parent.get("fields") or {}).get("summary") or ""}
            if parent else None,
            "points": points(fields, ids.get("points") or []),
            "sprint": sprint(fields.get(ids["sprint"])) if ids.get("sprint") else None,
            "blockedBy": blocked_by(fields.get("issuelinks") or [])}


def story(row: dict) -> str | None:
    """The key of a subtask's story (its parent), else None: a story's parent is its epic, no story."""
    return (row.get("parent") or {}).get("key") or None if row.get("subtask") else None
