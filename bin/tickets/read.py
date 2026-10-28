"""The read of your tickets, kept in <state_dir>/tickets/read.json; the tab draws it. It reads Jira at each check, in
a process of its own (bin/ticketread.py) so the check never waits for Jira, and at once when the tab opens with a
read older than one check (opened()), only with a Jira login (a site in Settings, an email and a token). The watcher,
its reads' processes, the Mac's page and the phone's may each find it due at once: the first writes its try under the
file's lock (claim()), so only that one asks Jira; a read runs until it ends or is STALE, and two checks within FLOOR
s read once. The file: {"at": the last read that worked, "site", "rows" (search.row(); your tickets, and those in
testing you had: testing.jql()), "family": the stories of your open subtasks and the subtasks of your open tickets
that are not yours (search.family(): the tab lists them, family.py tells from them what may start, nothing writes to
them but triage.py's assign of a subtask sorted as yours; a search that fails keeps the last ones of its tickets, named in "familyUnread", so none of those starts as a
ticket with no subtasks meanwhile), "sprints" and "points": whether those fields were found, "triedAt": the last try,
"reading": the try still running, and while the last try failed "failedAt", "error" and "refused" (Jira refused the
login)}. A failed read keeps the rows it had: the tab greys them. The failure goes to the Errors panel as any read's
(source "Jira"); a read that works again says so there."""
from __future__ import annotations

import contextlib
import os
import subprocess
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, jira, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, search, testing  # noqa: E402

FILE = "read.json"
FLOOR = 30                                             # s: two checks within it read Jira once
STALE = 120                                            # s: a read running longer is taken over: its process died
SCRIPT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "ticketread.py")
SOURCE, FAILED = "Jira", "My tickets' read of Jira failed"
FAMILY = "My tickets' read of your stories failed"     # the family search: the rows stay, grouped as before
AGAIN = "My tickets keeps its last read; the next check reads Jira again."
LOGIN = "Check the Jira site, email and token in Settings › Jira."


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


def done_keys(state_dir: str) -> set:
    """The keys of the tickets the kept read has as done (search.done()), yours and the family read's; empty with no read."""
    data = kept(state_dir)
    return {row["key"] for row in [*(data.get("family") or []), *(data.get("rows") or [])] if search.done(row)}


def site_of(config: dict) -> str:
    """The Jira site of the config, as the reads use it: "https://acme.atlassian.net", "" for none."""
    return jira.site_of(config)


def signed(host: Host, config: dict) -> bool:
    """True when Jira can be read: a site in Settings, and an email and a token saved."""
    return bool(host.jira.login(site_of(config)))


def due(before: dict, site: str, now: datetime, floor: float = FLOOR) -> bool:
    """True when the kept read is another site's, or no read runs (none, or one STALE s old) and the last try is
    `floor` s old (or its time does not read)."""
    if before.get("site") != site:
        return True
    running = clock.since(before.get("reading"), now)
    if running is not None and running < STALE:
        return False
    age = clock.since(before.get("triedAt"), now)
    return age is None or age >= floor


def claim(state_dir: str, site: str, at: str, now: datetime, floor: float = FLOOR) -> dict | None:
    """The kept read as it was, when a read is due, and this try written into the file as the one running; None when
    it is not due (another reader just tried, or reads now). Under the file's lock, so two readers never both find it
    due. Another site's rows go: the tab says "Reading Jira…" until the new site's read."""
    with files.locked(path(state_dir)):
        found = kept(state_dir)
        if not due(found, site, now, floor):
            return None
        before = settled(found)
        mine = before.get("site") == site
        files.write_json(path(state_dir), dict(before if mine else {"site": site}, triedAt=at, reading=at))
        return before


def opened(host: Host, config: dict, state_dir: str) -> dict:
    """The tab opened: Jira read here and now when the kept read is older than one check (FLOOR in Manual)."""
    return fresh(host, config, state_dir, max(FLOOR, int(config.get("check_interval") or 0)))


def at_check(host: Host, config: dict, state_dir: str) -> dict:
    """The check's read: claimed here, read by a process of its own (launch()), so the check goes on at once and its
    process may end first; the kept read as it is. Never raises."""
    def detached(host: Host, config: dict, state_dir: str, at: str, before: dict) -> dict:
        try:
            launch(state_dir, at)
        except OSError as failure:                        # no process to be had: reported as any failed read
            return failed(host, state_dir, site_of(config), at, before, failure)
        return kept(state_dir)
    return fresh(host, config, state_dir, FLOOR, detached)


def launch(state_dir: str, at: str) -> None:
    """bin/ticketread.py's run of the read claimed at `at`, detached: it outlives the check that started it."""
    subprocess.Popen([sys.executable, "-B", SCRIPT, "read", state_dir, at], stdin=subprocess.DEVNULL,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)


def run(host: Host, config: dict, state_dir: str, at: str) -> dict:
    """The read claimed at `at` (bin/ticketread.py), unless another reader took it over; the kept read after."""
    now = kept(state_dir)
    if now.get("reading") != at or now.get("site") != site_of(config):
        return now
    return read(host, config, state_dir, at, settled(now))


def settled(data: dict) -> dict:
    """A kept read without its running try."""
    return {key: value for key, value in data.items() if key != "reading"}


def fresh(host: Host, config: dict, state_dir: str, floor: float = FLOOR, reader=None) -> dict:
    """Reads Jira when it is due and can be read, by `reader` (read(): here and now); the kept read after. Never
    raises: a check goes on."""
    site, now = site_of(config), host.clock()
    at = now.strftime(clock.STAMP)
    try:
        before = claim(state_dir, site, at, now, floor) if signed(host, config) else None
    except OSError as failure:                            # a read-only or full disk: reported as any failed read
        return failed(host, state_dir, site, at, {}, failure)
    if before is None:
        return kept(state_dir)
    return (reader or read)(host, config, state_dir, at, before)


def read(host: Host, config: dict, state_dir: str, at: str, before: dict) -> dict:
    """Jira's read claimed at `at`, `before` the kept read as it was; the file written whole, without "reading"."""
    site = site_of(config)
    try:
        ids = fields.ids(host, site, state_dir)
        jql = testing.jql(testing.names(host, site, state_dir, config))
        me = search.myself(host, site)
        rows = [dict(search.row(issue, site, ids), me=me) for issue in search.issues(host, site, ids, jql)]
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
