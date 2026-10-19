"""Settings › Tickets › Jira moves: the four points of a ticket's work, each mapped to a Jira status and a How, in
config.json's `tickets.jira_moves` ({point: {"status", "how"}}). The points (POINTS): "start" (its session started: the
subtask, and its story while it is in To Do), "pr" (its PR opened), "merge" (its PR merged) and "story" (a story's last
subtask merged, or the PR of a ticket with no parent merged). A status is a name of the project's statuses, NONE for no
move; a How is "auto" (PR Watch moves it, By itself) or "ask" (the ticket's row asks first, Ask me). An empty or bad
value is the default (DEFAULT, for a new install only: a team with no Pending picks its own); the old
`in_progress_at_start: false` with no `jira_moves` is no move at "start". move.py makes the moves.
The statuses to pick from are read from Jira (/rest/api/3/project/<KEY>/statuses, each issue type's, for the project of
each ticket of the kept read) and kept in <state_dir>/tickets/projectstatuses.json, {"at", "site", "projects", "names"},
read again after fields.KEPT, for a new project or site, or when asked (Read again)."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, flow, read  # noqa: E402

POINTS = ("start", "pr", "merge", "story")             # in the order of a ticket's work
NONE = "—"                                             # a status that is no move
HOWS = ("auto", "ask")
DEFAULT = {"start": {"status": "In Progress", "how": "auto"}, "pr": {"status": "Pending", "how": "auto"},
           "merge": {"status": "Closed", "how": "auto"}, "story": {"status": "Ready to Test", "how": "ask"}}
OLD = "in_progress_at_start"                           # the switch Jira moves replace: off was no move at the start
FILE = "projectstatuses.json"
LIST = "/rest/api/3/project/{project}/statuses"
JIRAMOVES, READ, MOVE = "/api/tickets/jiramoves", "/api/tickets/jiramoves/read", "/api/tickets/jiramove"


def rows(config: dict) -> dict:
    """{point: (status or None, how)} of the config: each row as saved, a missing or bad part its default."""
    block = flow.block(config)
    saved = block.get("jira_moves")
    saved = saved if isinstance(saved, dict) else {}
    found = {}
    for point in POINTS:
        one = saved.get(point)
        one = one if isinstance(one, dict) else {}
        status, how = one.get("status"), one.get("how")
        status = status.strip() if isinstance(status, str) and status.strip() else DEFAULT[point]["status"]
        found[point] = (None if status == NONE else status, how if how in HOWS else DEFAULT[point]["how"])
    if block.get(OLD) is False and found["start"] == tuple(DEFAULT["start"].values()):
        found["start"] = (None, found["start"][1])           # the settings fill the rows in: an untouched start is the old switch's
    return found


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def _projects(state_dir: str) -> list:
    """The project keys of the kept read's rows, in the order first seen."""
    keys = [row["key"].rsplit("-", 1)[0] for row in read.kept(state_dir).get("rows") or []]
    return list(dict.fromkeys(keys))


def _names(host: Host, site: str, project: str) -> list:
    """The status names of a project, each issue type's in Jira's order. Raises core/jira.py's Failed."""
    listed = host.jira.call(site, LIST.format(project=project))
    return [one.get("name") for kind in listed if isinstance(kind, dict) for one in kind.get("statuses") or []
            if one.get("name")]


def statuses(host: Host, state_dir: str, fresh: bool = False) -> dict:
    """{"names", "projects", "at"} the statuses to pick from, as kept; read again (all projects of the kept read) when
    `fresh`, a day old, or another site's or projects'. A failed read keeps what was kept ("failed": why)."""
    config = dict(host.config(), state_dir=state_dir)
    site, projects, now = read.site_of(config), _projects(state_dir), host.clock()
    kept = files.read_json(path(state_dir))
    same = kept.get("site") == site and kept.get("projects") == projects
    age = clock.since(kept.get("at"), now)
    if same and not fresh and age is not None and age < fields.KEPT:
        return kept
    if not site or not projects or not read.signed(host, config):
        return kept if same else {"names": [], "projects": projects, "at": ""}
    try:
        names = list(dict.fromkeys(name for project in projects for name in _names(host, site, project)))
    except jira.Failed as failure:
        return dict(kept if same else {"names": [], "projects": projects, "at": ""}, failed=str(failure))
    found = {"at": now.strftime(clock.STAMP), "site": site, "projects": projects, "names": names}
    files.write_json(path(state_dir), found)
    return found


def shown(host: Host, state_dir: str, fresh: bool = False) -> dict:
    """The part's answer: {"names", "projects", "at", "rows": {point: {"status": a name or NONE, "how"}}}."""
    config = dict(host.config(), state_dir=state_dir)
    found = statuses(host, state_dir, fresh)
    return {"names": found.get("names") or [], "projects": found.get("projects") or [], "at": found.get("at") or "",
            "rows": {point: {"status": status or NONE, "how": how} for point, (status, how) in rows(config).items()}}


def routes(host: Host) -> dict:
    """{(method, path): handler(request, state_dir) -> (status, answer)}:
        GET  /api/tickets/jiramoves        the part's answer (shown()) from what is kept
        POST /api/tickets/jiramoves/read   the same, the statuses read from Jira again
    Move and Not now on a row's question (MOVE) are api.py's presses."""
    return {("GET", JIRAMOVES): lambda query, state_dir: (200, shown(host, state_dir)),
            ("POST", READ): lambda request, state_dir: (200, shown(host, state_dir, fresh=True))}
