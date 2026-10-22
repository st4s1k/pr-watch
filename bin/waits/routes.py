"""The wait mark's addresses on the dashboard (the host's routes point), for a My PRs card:
    POST /api/waits/set     {"ticket" (the card's), "repo", "pr", "who", "what", "link" ("" for none), "story" (true:
                            every PR of the ticket; else this PR and the ones on it)}: the form of its ⋯ menu's
                            "Waits for someone…" (the Mac only, on the page)
    POST /api/waits/clear   {"ticket", "repo", "pr"}: Clear on the mark's line (the phone too)
    POST /api/waits/after/clear  {"repo", "pr"}: Clear on the line of a PR it waits for that closed unmerged (after.py)
Each one line in actions.log, as the command's (bin/waitmark.py)."""
import sys
from typing import Any, Callable, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from waits import after, marks  # noqa: E402

SET, CLEAR, AFTER_CLEAR = "/api/waits/set", "/api/waits/clear", "/api/waits/after/clear"
YOU, WHERE = "you", "dashboard: its My PRs card"       # who set it, as the card says it; where, as actions.log does
Answer = Tuple[int, Dict[str, Any]]
UNASKED = 400, {"ok": False, "message": "send {\"ticket\": <its ticket>, \"repo\": <name>, \"pr\": <number>}"}


def asked(request: Dict[str, Any]) -> Optional[Tuple[str, marks.Place]]:
    """(ticket, (repo name, PR number, where)) a request names, or None."""
    ticket, name, number = (request.get(key) for key in ("ticket", "repo", "pr"))
    if not isinstance(ticket, str) or not ticket or not isinstance(name, str) or not name \
            or isinstance(number, bool) or not isinstance(number, int):
        return None
    return ticket, (name, number, WHERE)


def setter(host: Any) -> Callable[[Dict[str, Any], str], Answer]:
    def handler(request: Dict[str, Any], state_dir: str) -> Answer:
        found = asked(request)
        if not found:
            return UNASKED
        ticket, place = found
        mark, wrong = marks.put(state_dir, host.log, place, ticket, request, YOU, host.clock().strftime(clock.STAMP))
        if not mark:
            return 400, {"ok": False, "message": wrong}
        held = f"{ticket} waits for {mark['who']}: Merge holds its PRs" if not mark.get("pr") \
            else f"{place[0]} #{place[1]} and the PRs on it wait for {mark['who']}: Merge holds them"
        return 200, {"ok": True, "message": f"{held} until you clear it"}
    return handler


def clearer(host: Any) -> Callable[[Dict[str, Any], str], Answer]:
    def handler(request: Dict[str, Any], state_dir: str) -> Answer:
        found = asked(request)
        if not found:
            return UNASKED
        ticket, place = found
        said = f"{ticket} waits for nobody now" if marks.clear(state_dir, host.log, place, ticket) \
            else f"{ticket} had no wait mark"
        return 200, {"ok": True, "message": said}
    return handler


def after_clearer(host: Any) -> Callable[[Dict[str, Any], str], Answer]:
    def handler(request: Dict[str, Any], state_dir: str) -> Answer:
        name, number = request.get("repo"), request.get("pr")
        if not isinstance(name, str) or not name or isinstance(number, bool) or not isinstance(number, int):
            return 400, {"ok": False, "message": "send {\"repo\": <name>, \"pr\": <number>}"}
        said = "waits for no other PR now" if after.clear(state_dir, host.log, marks.pr_key(name, number)) \
            else "waited for no other PR"
        return 200, {"ok": True, "message": f"{name} #{number} {said}"}
    return handler


def table(host: Any) -> Dict[Tuple[str, str], Callable[[Dict[str, Any], str], Answer]]:
    """{(method, path): handler(request, state_dir) -> (status, answer)} on `host`."""
    return {("POST", SET): setter(host), ("POST", CLEAR): clearer(host), ("POST", AFTER_CLEAR): after_clearer(host)}
