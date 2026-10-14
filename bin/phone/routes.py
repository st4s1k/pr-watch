"""Settings' "Open on your phone" on the dashboard (the host's routes point):
    GET  /api/phone   {on, status (off, listening, no-network, other-network, port-taken), url, network, lines
                      [{text, level}], qr (an SVG of the url, "" when off)}
    POST /api/phone   {"on": true|false}: starts or stops the listener on this Mac's local network address, remembers
                      that network (on) and sets phone_access in config.json; answers {ok, message, phone} (phone: as
                      GET). DRY_RUN=1: says what it would do."""
from __future__ import annotations

import sys
import traceback
from typing import TYPE_CHECKING, Any, Callable, Dict, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from phone.access import SOURCE, Access  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host

PATH = "/api/phone"
Handler = Callable[[Any, str], Tuple[int, Dict[str, Any]]]


def table(host: Host, access: Access) -> Dict[Tuple[str, str], Handler]:
    """{(method, path): handler(request, state_dir) -> (status, answer)}, the handlers on `access`."""
    def answered(query: Any, state_dir: str) -> Tuple[int, Dict[str, Any]]:
        return 200, access.answer()

    def switched(request: Any, state_dir: str) -> Tuple[int, Dict[str, Any]]:
        try:
            result = access.switch(request, state_dir)
        except Exception as failure:
            result = {"ok": False, "message": f"not switched: {str(failure)[:200]}"}
            host.report(SOURCE, "error", f"Open on your phone failed: {failure}", traceback.format_exc(),
                        state_dir=state_dir)
        return 200 if result["ok"] else 400, result
    return {("GET", PATH): answered, ("POST", PATH): switched}
