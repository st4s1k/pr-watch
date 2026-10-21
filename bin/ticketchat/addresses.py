"""The Ticket chat's address on the dashboard (the host's routes point):
    GET /api/ticketchat?keys=A-1,B-2   {"ok", "chats": {key: {"id", "on", "line", "waits"}}} for each key with an open
                                       Ticket chat: its id, whether its session runs, the closed row's line and whether it
                                       waits for you (summary.py). Opens nothing."""
import sys
from typing import Any, Dict, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from ticketchat import spec, summary  # noqa: E402

PATH = "/api/ticketchat"


def table(host: Any) -> Dict[tuple, Any]:
    """{(method, path): handler(query, state_dir) -> (status, answer)} on `host`."""
    def chats(query: Mapping[str, Any], state_dir: str) -> tuple:
        given = query.get("keys")
        wanted = set(str((given[0] if isinstance(given, list) and given else given) or "").split(","))
        found = {}
        for one in chat.chats(state_dir):
            key = one["args"].get("key")
            if one["spec"] == spec.NAME and one["state"] != "ended" and key in wanted:
                line, waits = summary.line_of(chat.read(state_dir, one["id"]))
                found[key] = {"id": one["id"], "on": one["state"] == "started", "line": line, "waits": waits}
        return 200, {"ok": True, "chats": found}
    return {("GET", PATH): chats}
