"""Settings › Tickets' list of your own rules and skills as the tab's addresses (instructions.py): the list, the
watched repos an instruction may name, and Start in my session's skill (mysession.py); each change answers with the
list after it. Moved out of api.py, which may only shrink."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import instructions, mysession  # noqa: E402

INSTRUCTIONS = "/api/tickets/instructions"             # Settings › Tickets' list; its changes, each its own address
CHANGES = {INSTRUCTIONS + "/add": instructions.add, INSTRUCTIONS + "/edit": instructions.edit,
           INSTRUCTIONS + "/remove": instructions.remove, INSTRUCTIONS + "/mine": mysession.choose}


def repos(host: Host) -> list:
    """The watched repos' names: where an instruction may apply besides every repo."""
    return [repo["name"] for repo in host.config().get("repos") or []]


def yours(host: Host, state_dir: str) -> dict:
    """Settings › Tickets' list (instructions.listed()), and "mine": Start in my session's skill
    (mysession.shown())."""
    return dict(instructions.listed(state_dir, repos(host)), mine=mysession.shown(state_dir))


def changed(host: Host, which: str) -> Callable[[dict, str], tuple]:
    """The handler of a change of your instructions (CHANGES): its answer with the list after it."""
    def handle(request: dict, state_dir: str) -> tuple:
        status, said = CHANGES[which](state_dir, request or {}, repos(host))
        return status, dict(said, **yours(host, state_dir))
    return handle


def routes(host: Host) -> dict:
    """{(method, path): handler(request, state_dir) -> (status, answer)}: GET the list, POST each change."""
    return {("GET", INSTRUCTIONS): lambda query, state_dir: (200, yours(host, state_dir)),
            **{("POST", path): changed(host, path) for path in CHANGES}}
