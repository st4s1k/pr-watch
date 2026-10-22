"""The ticket a private review read, and what changed in Jira since: the review keeps a print of its ticket and the
ticket's story (record READ: {"at", "keys": {key: print}, "decisions": the print of the story's decisions,
bin/tickets/decisions.py}), each print a short hash of the text (summary and description), one of the comments (how
many, and each one's id and last edit) and the count, PR Watch's own comments left out (the story's status comment of
your account, and the ids its sessions recorded in core/jira.py's OWN); each check's Jira read of your PRs' tickets
(bin/selfticket.py) compares it with Jira now, and a change marks the review out of date (record KEY: {"say":
"ABC-123 edited", "at", "queued"}). The next check queues one recheck (bin/selfnews.py), which reads the ticket again
first (bin/selfstart.py: REREAD in its start file) and keeps a new print; its end drops the mark.

Jira's search may list only part of a ticket's comments: the count still catches a new one, but an edit of an older
comment it does not list can be missed.

Why: the maintainer, 2026-10-19: a PR is ready only when "it satisfies everything", "the latest status quo,
architecture + ticket + slack + jira corrections"."""
from __future__ import annotations

import hashlib
import json
import os
import sys
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jira  # noqa: E402
from core.host import Host  # noqa: E402
from myprs import criteria, decisioncheck  # noqa: E402

KEY = "ticketChanged"                                  # the record's mark: {"say", "at", "queued"}
READ = "ticketRead"                                    # the record's print of its ticket: {"at", "keys"}
REREAD = "ticketReread"                                # a start file's: this pass reads the ticket again for a change
SEARCH = "/rest/api/3/search/jql"
ME = "/rest/api/3/myself"
FIELDS = ["summary", "description", "comment", "parent", "issuetype"]
CHUNK = 100                                            # keys per search: a JQL of bounded length
GONE = 400                                             # Jira's answer to a search naming a key gone or not yours to see
CHANGED_LINE = ("ticket: changed since the last review ({say}): read it and its parent again first; write \"acs\" "
                "again from the new text")

Print = Dict[str, Any]                                 # {"text", "comments", "count", "parent"}


def short_hash(value: Any) -> str:
    return hashlib.sha1(json.dumps(value, sort_keys=True).encode()).hexdigest()[:12]


def own_ids() -> set:
    """The comment ids PR Watch's sessions recorded as theirs (jira-comment.py appends "<KEY> <id>" per line)."""
    try:
        with open(jira.OWN) as lines:
            return {line.split()[-1] for line in lines if line.strip()}
    except OSError:
        return set()


def is_status(body: Any) -> bool:
    """The comment opens with the heading "Status" (Jira's rich text, or a plain text's first line)."""
    if isinstance(body, str):
        return body.strip().lower().startswith("status")
    first = next(iter((body or {}).get("content") or []), {})
    words = "".join(one.get("text") or "" for one in first.get("content") or [])
    return first.get("type") == "heading" and words.strip().lower() == "status"


def is_own(one: Dict[str, Any], me: Optional[str], recorded: set) -> bool:
    """A comment PR Watch's sessions wrote: a recorded id, or the story's status comment of your account."""
    mine = bool(me) and (one.get("author") or {}).get("accountId") == me and is_status(one.get("body"))
    return mine or str(one.get("id")) in recorded


def print_of(fields: Dict[str, Any], me: Optional[str] = None, recorded: Optional[set] = None) -> Print:
    """One issue's print from its fields; PR Watch's own comments (is_own()) are left out of it."""
    said = fields.get("comment") or {}
    listed = said.get("comments") or []
    comments = [(one.get("id"), one.get("updated")) for one in listed if not is_own(one, me, recorded or set())]
    count = int(said.get("total") or len(listed)) - (len(listed) - len(comments))
    subtask = (fields.get("issuetype") or {}).get("subtask")
    return {"text": short_hash([fields.get("summary") or "", fields.get("description")]),
            "comments": short_hash([count, comments]), "count": count,
            "parent": (fields.get("parent") or {}).get("key") if subtask else None}


def _me(host: Host, site: str) -> Optional[str]:
    """Your Jira account's id, None when Jira does not say (the status comment then counts, as any other)."""
    try:
        return host.jira.call(site, ME).get("accountId")
    except jira.Failed:
        return None


def prints(host: Host, site: str, keys: List[str]) -> Dict[str, Print]:
    """{key: print} of the issues Jira finds of `keys`, one search per CHUNK keys; a search Jira refuses for a
    key gone or hidden asks key by key, and leaves that key out. Raises core/jira.py's Failed."""
    return _found(host, site, keys, _me(host, site), own_ids())


def _found(host: Host, site: str, keys: List[str], me: Optional[str], recorded: set) -> Dict[str, Print]:
    found: Dict[str, Print] = {}
    for start in range(0, len(keys), CHUNK):
        part = keys[start:start + CHUNK]
        try:
            page = host.jira.call(site, SEARCH, {"jql": f"key in ({', '.join(part)})", "fields": FIELDS,
                                                 "maxResults": CHUNK})
        except jira.Failed as failure:
            if failure.status != GONE:
                raise
            if len(part) > 1:                             # one key gone or hidden fails the whole search: each alone
                for key in part:
                    found.update(_found(host, site, [key], me, recorded))
            continue                                      # that one key alone: gone, as Jira no longer gives it
        for issue in page.get("issues") or []:
            found[issue["key"]] = print_of(issue.get("fields") or {}, me, recorded)
    return found


def snapshot(host: Host, site: str, key: str, at: str) -> Optional[Dict[str, Any]]:
    """The record's READ: the print of `key`, and of its story when it is a subtask. None with no site, no login, or
    a Jira that fails (never raises)."""
    if not site or not host.jira.login(site):
        return None
    try:
        keys = prints(host, site, [key])
        story = (keys.get(key) or {}).get("parent")
        if story:
            keys.update(prints(host, site, [story]))
    except jira.Failed:
        return None
    return {"at": at, "keys": keys} if keys else None


def changes(read: Dict[str, Any], now: Dict[str, Print]) -> str:
    """What changed since the print `read` was taken, per key ("ABC-123 edited, ABC-100 new comment"), or ""."""
    said = []
    for key, was in (read.get("keys") or {}).items():
        found = now.get(key)
        if not found:
            continue                                      # Jira no longer gives it: nothing to compare
        if found["text"] != was.get("text"):
            said.append(f"{key} edited")
        elif found["count"] > int(was.get("count") or 0):
            said.append(f"{key} new comment")
        elif found["comments"] != was.get("comments"):
            said.append(f"{key} comment changed")
    return ", ".join(said)


def marked(record: Optional[Dict[str, Any]]) -> bool:
    """The ticket changed since this review read it."""
    return bool((record or {}).get(KEY))


def words(record: Optional[Dict[str, Any]]) -> Optional[str]:
    """What changed, for the card ("ABC-123 edited"), or None."""
    return ((record or {}).get(KEY) or {}).get("say") or None


def spent(record: Optional[Dict[str, Any]]) -> bool:
    """Marked and queued, but a pass ended since the mark with no new print (Jira failed it): the mark needs another
    recheck."""
    record = record or {}
    return (marked(record) and bool(record[KEY].get("queued"))
            and str(record.get("reviewedAt") or "") > str(record[KEY].get("at") or ""))


def unqueued(record: Optional[Dict[str, Any]]) -> bool:
    """Marked, and no recheck queued for the mark yet."""
    return marked(record) and not (record or {})[KEY].get("queued")


def fields(old: Dict[str, Any], draft: Dict[str, Any]) -> Dict[str, Any]:
    """The record's READ and KEY after a pass: the print this pass took (draft: its start file's), else the earlier
    one of the same ticket, and the earlier mark while no new print was taken (a recheck under a change that could not
    read Jira stays out of date); and the review's verdicts on the story's decisions (decisioncheck.py)."""
    same = criteria.same_ticket(old, draft)
    read = draft.get(READ) or (old.get(READ) if same else None)
    mark = old.get(KEY) if same and not draft.get(READ) else None
    return {**({READ: read} if read else {}), **({KEY: mark} if mark else {}), **decisioncheck.fields(old, draft, same)}


def reads(old: Dict[str, Any], key: str, again: bool) -> bool:
    """This pass reads the ticket `key` (criteria.read_ticket()): a print of it is taken for its record."""
    return criteria.read_ticket(old, {"ticket": key}, again)
