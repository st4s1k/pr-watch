"""POST /api/rules/check {"config": the Settings form as Save would send it}: what the check finds on each rule and
the effective settings grid (rulecheck.py), for the rules as edited, unsaved. Nothing is written. The page asks as the
rules, the groups, the repos or the switches change (ui/rules/). Its address is on the host's routes point
(api.register)."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from settings.loading import expand  # noqa: E402
from settings.rulecheck import table  # noqa: E402

PATH = "/api/rules/check"
UNASKED = 400, {"ok": False, "message": "send {\"config\": <the Settings form's config>}"}


def form(request: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """The config a request sends, its lists kept to the shapes the table reads (a repo with no owner/name yet, a
    rule that is no object: left out), or None when it sends none."""
    given = request.get("config")
    if not isinstance(given, dict):
        return None
    repos = [entry for entry in given.get("repos") or [] if isinstance(entry, dict)
             and isinstance(entry.get("repo"), str) and "/" in entry["repo"]]
    rules = given["rules"] if isinstance(given.get("rules"), list) else []
    groups = {name: [login for login in logins if isinstance(login, str)] for name, logins in given["groups"].items()
              if isinstance(name, str) and isinstance(logins, list)} if isinstance(given.get("groups"), dict) else {}
    return dict(given, repos=repos, rules=[rule if isinstance(rule, dict) else {} for rule in rules], groups=groups)


def check(host: Host, request: Dict[str, Any], state_dir: Optional[str] = None) -> Tuple[int, Dict[str, Any]]:
    """(status, {"ok", "rules", "grid"}) for the form a request sends, filled in on `host` as config.json would be."""
    raw = form(request)
    if raw is None:
        return UNASKED
    try:
        config = expand(host, raw)
    except Exception as failure:                        # a value no Save would take: the page keeps what it showed
        return 200, {"ok": False, "message": f"not checked: {one_line(failure, 200)}"}
    return 200, dict(table(config), ok=True)


def routes(host: Host) -> Dict[Tuple[str, str], Callable[..., Tuple[int, Dict[str, Any]]]]:
    """Its address on the host's routes point: {(method, path): handler(request, state_dir)}."""
    return {("POST", PATH): lambda request, state_dir=None: check(host, request, state_dir)}
