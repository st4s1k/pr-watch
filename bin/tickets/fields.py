"""Which of Jira's fields hold a ticket's sprint and its story points. Their ids differ per site, so they are found by
their schema, never by a name a site may translate: the sprint is Jira Software's gh-sprint field; the points are
jsw-story-points (team-managed projects) or the number field named "Story Points" (company-managed), both when a site
has both. Read from /rest/api/3/field once a day and kept in <state_dir>/tickets/fields.json: {"at", "site", "sprint":
its id or None, "points": [ids]}. A field not found is None or []: the tab hides its column, never shows a wrong
value."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.host import Host  # noqa: E402

FOLDER = "tickets"                                     # in the state folder: this feature's files
FILE = "fields.json"
FIELDS = "/rest/api/3/field"
SPRINT = "com.pyxis.greenhopper.jira:gh-sprint"
POINTS = "com.pyxis.greenhopper.jira:jsw-story-points"
NUMBER = "com.atlassian.jira.plugin.system.customfieldtypes:float"
POINTS_NAME = "story points"                           # the company-managed field: a number field of this name
KEPT = 86400                                           # s the ids are kept: once a day


def found(listed: list) -> dict:
    """{"sprint": id or None, "points": [ids]} of /rest/api/3/field's list."""
    def custom(field: dict) -> str:
        return (field.get("schema") or {}).get("custom") or ""
    numbers = [field["id"] for field in listed
               if custom(field) == NUMBER and (field.get("name") or "").strip().lower() == POINTS_NAME]
    return {"sprint": next((field["id"] for field in listed if custom(field) == SPRINT), None),
            "points": [field["id"] for field in listed if custom(field) == POINTS] + numbers}


def ids(host: Host, site: str, state_dir: str) -> dict:
    """The kept ids of `site`, asked of Jira again when a day old or another site's. Raises core/jira.py's Failed."""
    path, now = os.path.join(state_dir, FOLDER, FILE), host.clock()
    kept = files.read_json(path)
    age = clock.since(kept.get("at"), now)
    if kept.get("site") == site and age is not None and age < KEPT:
        return kept
    listed = host.jira.call(site, FIELDS)
    fresh = dict(found(listed if isinstance(listed, list) else []), site=site, at=now.strftime(clock.STAMP))
    files.write_json(path, fresh)
    return fresh
