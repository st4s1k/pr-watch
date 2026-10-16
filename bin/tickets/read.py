"""The read of your tickets, kept in <state_dir>/tickets/read.json; the tab draws it. It reads Jira at a check, at most
once every EVERY s, and at once when the tab opens with an older read (fresh()), only with a Jira login (a site in
Settings, an email and a token). The watcher, the Mac's page and the phone's may each find it due at once: the first
writes its try under the file's lock (claim()), so only that one asks Jira. The file: {"at": the last read that worked,
"site", "rows" (search.row(); your tickets, and those in testing you had: testing.jql()), "family": the stories of
your open subtasks and the subtasks of your open tickets that are not yours (search.family(): the tab lists them,
family.py tells from them what may start, nothing writes to them; a search that fails keeps the last ones of its
tickets, named in "familyUnread", so none of those starts as a ticket with no subtasks meanwhile), "sprints" and
"points": whether those fields were found, "triedAt": the last try, and while the last try failed "failedAt", "error"
and "refused" (Jira refused the login)}. A failed read keeps the rows it had: the tab greys them. The failure goes to
the Errors panel as any read's (source "Jira"); a read that works again says so there."""
from __future__ import annotations

import contextlib
import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, jira, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, search, testing  # noqa: E402

FILE = "read.json"
EVERY = 300                                            # s: Jira is asked at most this often
SOURCE, FAILED = "Jira", "My tickets' read of Jira failed"
FAMILY = "My tickets' read of your stories failed"     # the family search: the rows stay, grouped as before
AGAIN = "My tickets keeps its last read; the next check reads Jira again."
LOGIN = "Check the Jira site, email and token in Settings › Jira & references."


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """The kept read, {} before the first."""
    return files.read_json(path(state_dir))


def story_of(state_dir: str, key: str) -> str | None:
    """The story of ticket `key` when the kept read has it as a subtask (search.story()), yours or one of the family
    read's, else None."""
    return stories(state_dir).get(key)


def stories(state_dir: str) -> dict:
    """{subtask: its story} of every subtask the kept read has, yours and the family read's: one read of the file."""
    data = kept(state_dir)
    return {row["key"]: search.story(row) for row in [*(data.get("family") or []), *(data.get("rows") or [])]
            if search.story(row)}


def site_of(config: dict) -> str:
    """The Jira site of the config, as the reads use it: "https://acme.atlassian.net", "" for none."""
    return (config.get("jira_site") or "").strip().rstrip("/")


def signed(host: Host, config: dict) -> bool:
    """True when Jira can be read: a site in Settings, and an email and a token saved."""
    return bool(host.jira.login(site_of(config)))


def due(before: dict, site: str, now: datetime) -> bool:
    """True when the kept read is another site's, or its last try is EVERY s old (or its time does not read)."""
    age = clock.since(before.get("triedAt"), now)
    return before.get("site") != site or age is None or age >= EVERY


def claim(state_dir: str, site: str, at: str, now: datetime) -> dict | None:
    """The kept read as it was, when a read is due, and this try written into the file; None when it is not due
    (another reader just tried). Under the file's lock, so two readers never both find it due. Another site's rows
    go: the tab says "Reading Jira…" until the new site's read."""
    with files.locked(path(state_dir)):
        before = kept(state_dir)
        if not due(before, site, now):
            return None
        mine = before.get("site") == site
        files.write_json(path(state_dir), dict(before, triedAt=at) if mine else {"site": site, "triedAt": at})
        return before


def fresh(host: Host, config: dict, state_dir: str) -> dict:
    """Reads Jira when it is due and can be read; the kept read after. Never raises: a check goes on."""
    site, now = site_of(config), host.clock()
    at = now.strftime(clock.STAMP)
    try:
        before = claim(state_dir, site, at, now) if signed(host, config) else None
    except OSError as failure:                            # a read-only or full disk: reported as any failed read
        return failed(host, state_dir, site, at, {}, failure)
    if before is None:
        return kept(state_dir)
    try:
        ids = fields.ids(host, site, state_dir)
        jql = testing.jql(testing.names(host, site, state_dir, config))
        rows = [search.row(issue, site, ids) for issue in search.issues(host, site, ids, jql)]
        family, unread = family_of(host, site, ids, rows, state_dir, before)
        after = {"at": at, "site": site, "triedAt": at, "sprints": bool(ids.get("sprint")),
                 "points": bool(ids.get("points")), "rows": rows, **({"family": family} if family else {}),
                 **({"familyUnread": unread} if unread else {})}
        files.write_json(path(state_dir), after)
    except Exception as failure:                          # Jira down, the login refused, a full disk
        return failed(host, state_dir, site, at, before, failure)
    host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    return after


def family_of(host: Host, site: str, ids: dict, rows: list, state_dir: str, before: dict) -> tuple:
    """(the stories of your open subtasks and the other subtasks of your tickets (search.family()), the keys whose
    search failed). For those, the last read's rows stay, and the failure goes to the Errors panel as a warning until
    it works: the rows still show."""
    found, unread, failure = search.family(host, site, ids, rows)
    if not failure:
        host.recovered(SOURCE, FAMILY, state_dir=state_dir, prefix=True)
        return found, []
    host.report(SOURCE, "warning", f"{FAMILY}: {log.one_line(failure, 200)}", fix_hint=AGAIN,
                state_dir=state_dir, recovers=True)
    missed, known = set(unread), {one["key"] for one in found}
    kept = [one for one in (before.get("family") or []) if before.get("site") == site and one["key"] not in known
            and (one["key"] in missed or search.story(one) in missed)]
    return found + kept, unread


def failed(host: Host, state_dir: str, site: str, at: str, before: dict, failure: Exception) -> dict:
    """A read that failed: the rows read before stay, with when and why; the Errors panel hears of it."""
    refused = isinstance(failure, jira.Refused)
    after = dict(before if before.get("site") == site else {}, site=site, triedAt=at, failedAt=at,
                 error=log.one_line(failure, 200), refused=refused)
    host.report(SOURCE, "warning" if isinstance(failure, jira.Failed) else "error",
                f"{FAILED}: {log.one_line(failure, 200)}", fix_hint=LOGIN if refused else AGAIN,
                state_dir=state_dir, recovers=True)
    with contextlib.suppress(OSError):                    # a full disk: the tab keeps the last file
        files.write_json(path(state_dir), after)
    return after
