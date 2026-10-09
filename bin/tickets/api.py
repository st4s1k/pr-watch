"""My tickets: your Jira tickets that are not done, read at a check and kept in the state folder, and the tab's words
(README.md beside it: what it takes, what it gives, the files it owns). Read only: it writes nothing to Jira.
register(host) reads Jira after each check of the watcher, when due (read.py); routes(host, on) are the tab's
addresses, wired by the dashboard with what is on each ticket from its side (`on`); step(), ask() and work() are what
PR Watch's own session on a ticket reports in its folder (work.py), through pr-watch-ctl.sh (bin/ticketctl.py)."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import fields, read, view, work as ticketwork  # noqa: E402

FOLDER = fields.FOLDER                                 # its folder in the state folder
STEPS = ticketwork.STEPS                               # the steps its own session on a ticket reports, in order
SOURCE = read.SOURCE                                   # its failures' source in the Errors panel
TICKETS, READ = "/api/tickets", "/api/tickets/read"


def answer(host: Host, state_dir: str, on: Callable[[dict], dict], fresh: bool = False) -> dict:
    """The tab's answer (view.view()): the kept read, or with `fresh` Jira read first when it is due (the tab opened).
    on(config) -> {key: {"pr": {repo, number}} or {"session": its name}}, asked only with a Jira login."""
    config = dict(host.config(), state_dir=state_dir)
    login = read.signed(host, config)
    kept = read.fresh(host, config, state_dir) if fresh else read.kept(state_dir)
    if kept.get("site") != read.site_of(config):
        kept = {}                                         # another site's read: none of yours
    return view.view(kept, login, on(config) if login else {}, host.clock())


def routes(host: Host, on: Callable[[dict], dict]) -> dict:
    """{(method, path): handler(request, state_dir) -> (status, answer)}:
        GET  /api/tickets        the tab's answer from the kept read
        POST /api/tickets/read   the same, Jira read first when its read is EVERY s old: the tab opened"""
    return {("GET", TICKETS): lambda query, state_dir: (200, answer(host, state_dir, on)),
            ("POST", READ): lambda request, state_dir: (200, answer(host, state_dir, on, fresh=True))}


def step(state_dir: str, key: str, name: str, at: datetime) -> dict:
    """PR Watch's session on ticket `key` starts step `name` (STEPS); ValueError for a key or step that is none."""
    return ticketwork.step(state_dir, key, name, at)


def ask(state_dir: str, key: str, question: str, at: datetime) -> dict:
    """That session asks you `question` and waits; ValueError for a key that is none or a question that is no line."""
    return ticketwork.ask(state_dir, key, question, at)


def work(state_dir: str, key: str) -> dict:
    """What that session said: {"step", "stepAt", "question", "askedAt"} as kept, and "plan" (its plan.md's facts)."""
    return ticketwork.record(state_dir, key)


def register(host: Host) -> None:
    """Reads Jira after each check of the watcher, when due and logged in."""
    host.on("check", lambda config, state_dir, at: read.fresh(host, config, state_dir))
