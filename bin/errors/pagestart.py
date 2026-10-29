"""POST /api/page-error (the errors' routes): a page that could not start (dashboard/startguard.js) leaves one record
in Errors, so the cause is kept also when nobody looks at the page."""
from __future__ import annotations

import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402

WHERE = {"dashboard": "The page", "panel": "The menu-bar panel"}   # which page said it
FIX_HINT = ("Press Reload on its line. If it stays, quit PR Watch and open it again: the dashboard then starts on the "
            "code installed now.")
LATE_HINT = "Reload the page. If it comes back, the card that broke needs a fix."


def failed(host: Host, request: Dict[str, Any], state_dir: str) -> Dict[str, Any]:
    """Reports the page's error once per distinct message (a repeat counts up). Returns the answer."""
    message = " ".join(str(request.get("message") or "no message").split())[:300]
    page = WHERE.get(str(request.get("page")), WHERE["dashboard"])
    stack = str(request.get("stack") or "")[:4000] or None
    what = "hit an error" if request.get("late") else "could not start"   # late: after the first data
    host.report("dashboard", "error", f"{page} {what}: {message}", stack, LATE_HINT if request.get("late") else FIX_HINT,
                state_dir=state_dir)
    return {"ok": True}
