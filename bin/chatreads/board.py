"""board: the open tickets of the team's Jira project (the key jira_team starts with, else your own open tickets), or a
search by words (JQL `text ~`, done tickets too: a duplicate may be closed). Reads only: one search, no write. The search
itself, the project key and the JQL quoting are `reads`' (bin/chatreadsctl.py: My tickets' own)."""
import sys
from typing import Any, List, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chatreads.repos import said  # noqa: E402
from core import jira  # noqa: E402

OPEN = "statusCategory != Done"
LIMIT = 300                                            # tickets printed: a hard limit, said when it cuts


def jql_of(reads: Any, project: str, words: str) -> str:
    """The search: the open tickets in rank order, or those with `words` in them, newest change first."""
    scope = f"project = {project}" if project else ""
    if words:
        return " AND ".join(filter(None, [scope, f"text ~ {reads.quoted(words)}"])) + " ORDER BY updated DESC"
    return f"{scope or 'assignee = currentUser()'} AND {OPEN} ORDER BY Rank ASC"


def row(issue: Mapping[str, Any]) -> str:
    """"SHOP-12 · Refund a cancelled order · In Progress · Ana"."""
    fields = issue.get("fields") or {}
    return " · ".join([issue["key"], said(fields.get("summary")), said((fields.get("status") or {}).get("name")),
                       said((fields.get("assignee") or {}).get("displayName")) or "unassigned"])


def run(host: Any, config: Mapping[str, Any], rest: List[str], reads: Any) -> int:
    """board [open] | board <words>."""
    words = "" if rest in ([], ["open"]) else " ".join(rest)
    site = jira.site_of(config)
    if not site:
        raise ValueError("Jira is not set up: add your Jira site in Settings.")
    if host.jira is None or not host.jira.login(site):
        raise ValueError("No Jira login is saved: add your email and token on the setup page.")
    found = reads.issues(host, site, jql_of(reads, reads.project(config) or "", words))
    for issue in found[:LIMIT]:
        print(row(issue))
    if len(found) > LIMIT:
        print(f"cut at {LIMIT} of {len(found)} tickets: search by words to narrow it")
    return 0
