"""A ticket in testing stays yours, whoever has it now: a tester takes it, the work is still yours (the maintainer,
2026-10-15). A testing status: its name has "test" or "QA" (In Testing, Ready for QA), or Settings › Tickets'
Testing statuses names it (`tickets.testing_statuses`, names split by commas, case ignored). My tickets' search
(jql()) reads your tickets and those you had that are in a testing status now; Jira's status names come from
/rest/api/3/status once a day, kept in <state_dir>/tickets/statuses.json: {"at", "site", "names"}. left.py asks
named() of a ticket's status, so one in testing is never "reassigned"."""
from __future__ import annotations

import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, flow  # noqa: E402

SETTING = "testing_statuses"                           # Settings › Tickets' Testing statuses, in config's "tickets"
WORDS = re.compile(r"test|\bqa\b", re.IGNORECASE)      # a status name of testing: In Testing, Ready for QA
FILE = "statuses.json"
STATUSES = "/rest/api/3/status"
KEPT = fields.KEPT                                     # s the names are kept: once a day, as the fields' ids
MINE = "assignee = currentUser()"
ORDER = " ORDER BY Rank ASC"


def settings(config: dict) -> list:
    """The names Settings › Tickets' Testing statuses gives, as typed: "Verify, UAT" is ["Verify", "UAT"]."""
    given = flow.block(config).get(SETTING)
    return [name.strip() for name in given.split(",") if name.strip()] if isinstance(given, str) else []


def named(name: str | None, config: dict) -> bool:
    """True for a status name of testing (WORDS, or one of settings())."""
    text = (name or "").strip()
    return bool(text) and (bool(WORDS.search(text)) or text.lower() in {one.lower() for one in settings(config)})


def names(host: Host, site: str, state_dir: str, config: dict) -> list:
    """The testing statuses of `site`: Jira's status names that are testing (named(): by their words or Settings'),
    each once, case ignored, as Jira spells them. A name in Settings that Jira has no status of stays out: the search
    would fail on it. Jira is asked again when the kept names are a day old or another site's. Raises core/jira.py's
    Failed."""
    path, now = os.path.join(state_dir, fields.FOLDER, FILE), host.clock()
    kept = files.read_json(path)
    age = clock.since(kept.get("at"), now)
    if kept.get("site") != site or age is None or age >= KEPT:
        listed = host.jira.call(site, STATUSES)
        kept = {"at": now.strftime(clock.STAMP), "site": site,
                "names": [one["name"] for one in listed if isinstance(one, dict) and isinstance(one.get("name"), str)]
                if isinstance(listed, list) else []}
        files.write_json(path, kept)
    found = {}
    for name in kept.get("names") or []:
        if named(name, config):
            found.setdefault(name.lower(), name)
    return list(found.values())


def quoted(name: str) -> str:
    """A status name as JQL takes it: in double quotes, its own quotes and backslashes escaped."""
    return '"' + name.replace("\\", "\\\\").replace('"', '\\"') + '"'


def jql(testing: list) -> str:
    """My tickets' search: your tickets, and those you had that are in a testing status now (assignee was
    currentUser()), in Jira's rank."""
    if not testing:
        return MINE + ORDER
    return f"{MINE} OR (assignee was currentUser() AND status in ({', '.join(quoted(one) for one in testing)})){ORDER}"
