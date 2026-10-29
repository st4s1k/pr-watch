"""Your Jira tickets: every issue assigned to you, done or not, in Jira's rank, read through /rest/api/3/search/jql (the
old /search is retired) page by page with its nextPageToken: every one, cut only at a hard limit of PAGES pages. Each
issue becomes one row of facts (row()); the tab's words are view.py's. What acts on a ticket (Plan, Build, Start)
takes the ones not done (not_done()). More searches, one per CHUNK tickets, read the stories of your open subtasks
and the subtasks of those and of your open tickets, whoever's, with whose each one is (family()): the tab draws every subtask under its
ticket, and family.py tells from them what may start. subtasks() reads one story's subtasks, whoever's, for the guard
of PR Watch's session on it (bin/ticketstart.py). My tickets' own search is testing.jql(): your tickets in testing
stay yours."""
from __future__ import annotations

import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import keys  # noqa: E402

FAMILY = "{stories}(parent in ({parents}) AND issuetype in subTaskIssueTypes()) ORDER BY Rank ASC"   # and subtasks
STORIES = "key in ({keys}) OR "                       # FAMILY's stories of your open subtasks
CHUNK = 100                                            # tickets per FAMILY search: a JQL of bounded length
SUBTASKS = "parent = {key} ORDER BY Rank ASC"          # one story's subtasks
SEARCH = "/rest/api/3/search/jql"
PAGE = 100                                             # issues per page: Jira's most
DESCRIPTION = 20000                                    # letters of a description kept
PAGES = 50                                             # 5,000 tickets, Done ones too: a hard limit, years of work
BASE = ("summary", "status", "issuetype", "priority", "parent", "issuelinks", "components", "description")
BLOCKED_BY = "is blocked by"                           # Jira's Blocks link, read from the blocked ticket
DEPENDS_ON = "depends on"                              # Jira's Depends link, read from the ticket that depends
DONE = "done"                                          # a status category: the work is over
CLOSED = "closed"                                      # a sprint's state: over
TODO = "new"                                           # a status category: not started (To Do)
PROGRESS = "indeterminate"                             # a status category: started (In Progress, In Review)


def issues(host: Host, site: str, ids: dict, jql: str, more: tuple = ()) -> list:
    """Every issue of `jql` (My tickets': testing.jql()), in rank order, with the fields a row needs and `more`. Raises core/jira.py's
    Failed."""
    return pages(host, site, jql, list(BASE) + list(more) + ([ids["sprint"]] if ids.get("sprint") else []) + list(ids.get("points") or []))


def pages(host: Host, site: str, jql: str, wanted: list) -> list:
    """Every issue of `jql` with the fields `wanted`, page by page, cut at PAGES pages: the one search every reader of
    Jira's issues goes through (My tickets, the ticket-change check). Raises core/jira.py's Failed."""
    found, token = [], None
    for _ in range(PAGES):
        body = dict({"jql": jql, "fields": wanted, "maxResults": PAGE}, **({"nextPageToken": token} if token else {}))
        page = host.jira.call(site, SEARCH, body)
        found += page.get("issues") or []
        token = page.get("nextPageToken")
        if page.get("isLast") or not token:
            break
    return found


def myself(host: Host, site: str) -> str:
    """Your Jira display name, "" when Jira does not say."""
    try:
        return jira.me(site, host.jira).get("displayName") or ""
    except jira.Failed:
        return ""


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


def ended(one: dict) -> tuple:
    """A closed sprint's place: by when it ended, "end" (none: first), then its id; the last one ended is the most."""
    return moment(one.get("end")) or datetime.min.replace(tzinfo=timezone.utc), one.get("id") or 0


def shaped(one: dict, state: str) -> dict:
    """One of Jira's sprints as a row keeps it: {"id", "name", "state", "start", "end"}; a closed one ended when it
    was completed."""
    end = (one.get("completeDate") or one.get("endDate")) if state == CLOSED else one.get("endDate")
    return {"id": one.get("id"), "name": one.get("name") or "", "state": state, "start": one.get("startDate"),
            "end": end}


def sprint(values: list | None) -> dict | None:
    """The sprint a ticket counts in: an active one (the one that ends first), else the next future one; a closed one
    does not count, so a ticket only in closed sprints has none (past() names its last). shaped() or None."""
    listed = [one for one in values or [] if isinstance(one, dict)]
    for state, by in (("active", "endDate"), ("future", "startDate")):
        found = sorted((one for one in listed if one.get("state") == state), key=lambda one: soonest(one, by))
        if found:
            return shaped(found[0], state)
    return None


def past(values: list | None) -> dict | None:
    """The last closed sprint a ticket was in (where its Done shows), shaped(); None for none."""
    closed = [shaped(one, CLOSED) for one in values or [] if isinstance(one, dict) and one.get("state") == CLOSED]
    return max(closed, key=ended, default=None)


def category(fields: dict) -> str:
    """A ticket's status category, Jira's key for it: new, indeterminate or done; "" for none."""
    return ((fields.get("status") or {}).get("statusCategory") or {}).get("key") or ""


def blocked_by(links: list) -> list:
    """The keys of the tickets not done that block this one."""
    return linked(links, "inward", BLOCKED_BY)


def depends_on(links: list) -> list:
    """The keys of the tickets not done that this one depends on."""
    return linked(links, "outward", DEPENDS_ON)


def needs(row: dict) -> set:
    """The keys of the open tickets a row needs first: those that block it or that it depends on."""
    return {*(row.get("blockedBy") or []), *(row.get("dependsOn") or [])}


def linked(links: list, side: str, words: str) -> list:
    """The keys of the tickets not done on `side` ("inward" or "outward") of this one's links whose words there are
    `words` (Jira's, case ignored)."""
    issue = f"{side}Issue"
    return [link[issue].get("key") for link in links
            if ((link.get("type") or {}).get(side) or "").lower() == words and link.get(issue)
            and category(link[issue].get("fields") or {}) != DONE]


def flat_text(node) -> str:
    """The words and links of a Jira description (a document of nested nodes, or plain text), in one string: every
    "text", "url" and "href" in it. Start's pick of a repo reads it (pick.py)."""
    if isinstance(node, str):
        return node
    if isinstance(node, list):
        return " ".join(filter(None, map(flat_text, node)))
    if not isinstance(node, dict):
        return ""
    own = [node[name] for name in ("text", "url", "href") if isinstance(node.get(name), str)]
    return " ".join(own + [flat_text(node.get(name)) for name in ("attrs", "marks", "content")])


def kept_doc(node):
    """The description in Jira's own format for the page: a document cut after the last whole top node that fits the
    DESCRIPTION cap (never half a node), plain text cut to it, else None."""
    if isinstance(node, str):
        return node[:DESCRIPTION] or None
    if not isinstance(node, dict) or not isinstance(node.get("content"), list):
        return None
    kept, used = [], 0
    for one in node["content"]:
        used += len(flat_text(one)) + 1
        if used > DESCRIPTION:
            break
        kept.append(one)
    return dict(node, content=kept)


def row(issue: dict, site: str, ids: dict) -> dict:
    """One ticket's facts: {key, title, url, status, category (Jira's status category: new, indeterminate, done), type,
    subtask (its type is a subtask's), priority, parent ({key, title} or None), points (or None), sprint (sprint()),
    past (past()), blockedBy, dependsOn, linked (every linked key, done or not), components (their names), description (flat_text(), for Start's pick of
    a repo, pick.py), descriptionDoc (the description in Jira's own format, kept_doc(), for the page)}."""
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
            "past": past(fields.get(ids["sprint"])) if ids.get("sprint") else None,
            "blockedBy": blocked_by(fields.get("issuelinks") or []),
            "dependsOn": depends_on(fields.get("issuelinks") or []),
            "linked": [link[side].get("key") for link in fields.get("issuelinks") or []
                       for side in ("inwardIssue", "outwardIssue") if link.get(side)],
            "components": [one["name"] for one in fields.get("components") or [] if isinstance(one, dict)
                           and one.get("name")],
            "description": flat_text(fields.get("description")).strip()[:DESCRIPTION],
            "descriptionDoc": kept_doc(fields.get("description"))}


def stories(rows: list) -> list:
    """The keys of the stories of your subtasks not done, in rank order: the ones family() reads."""
    return list(dict.fromkeys(story(row) for row in not_done(rows) if story(row)))


def parents(rows: list) -> list:
    """The keys whose subtasks family() reads: the stories of your open subtasks, then your tickets not done that are
    no subtask, each once, in rank order."""
    return list(dict.fromkeys([*stories(rows), *(row["key"] for row in not_done(rows) if not row.get("subtask"))]))


def family(host: Host, site: str, ids: dict, rows: list) -> tuple:
    """(rows, unread, failure): the stories of your open subtasks, and the subtasks of those and of your tickets not
    done, that are not yours, as rows (row()) with "assignee", whose it is ("" for nobody), a search per CHUNK tickets,
    every page; unread: the keys of parents() whose search failed (a key Jira refuses fails its own CHUNK only), and
    the first failure (core/jira.py's Failed), None when all were read."""
    wanted, asked, yours = set(stories(rows)), parents(rows), {one["key"] for one in rows}
    found, unread, failure = [], [], None
    for at in range(0, len(asked), CHUNK):
        part = asked[at:at + CHUNK]
        heads = [key for key in part if key in wanted]
        jql = FAMILY.format(stories=STORIES.format(keys=", ".join(heads)) if heads else "", parents=", ".join(part))
        try:
            found += issues(host, site, ids, jql, ("assignee",))
        except jira.Failed as failed:
            unread, failure = unread + part, failure or failed
    return [dict(row(issue, site, ids), assignee=((issue.get("fields") or {}).get("assignee") or {}).get("displayName")
                 or "") for issue in found if issue["key"] not in yours], unread, failure


def subtasks(host: Host, site: str, key: str) -> list:
    """The keys of story `key`'s subtasks, whoever's, done or not, in rank order: one search, every page. ValueError
    for a key that is no Jira key (it would change the search); raises core/jira.py's Failed."""
    return [issue["key"] for issue in issues(host, site, {}, SUBTASKS.format(key=keys.checked(key)))]


def story(row: dict) -> str | None:
    """The key of a subtask's story (its parent), else None: a story's parent is its epic, no story."""
    return (row.get("parent") or {}).get("key") or None if row.get("subtask") else None


def done(row: dict) -> bool:
    """True for a ticket whose work is over: Jira's Done category."""
    return row.get("category") == DONE


def not_done(rows: list) -> list:
    """The rows of the tickets not done, in their order: the ones anything may act on."""
    return [row for row in rows if not done(row)]

