"""POST /api/rules/check {"config": the Settings form as Save would send it}: what the check finds on each rule and
the effective settings grid (bin/rulemodel.py), for the rules as edited, unsaved. Nothing is written. The page asks
as the rules, the groups, the repos or the switches change (ui/rules/). Its address is on the host's routes point,
hooked when the dashboard imports this module."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
import rulemodel  # noqa: E402

PATH = "/api/rules/check"
UNASKED = 400, {"ok": False, "message": "send {\"config\": <the Settings form's config>}"}


def form(request):
    """The config a request sends, its lists kept to the shapes the table reads (a repo with no owner/name yet, a
    rule that is no object: left out), or None when it sends none."""
    given = request.get("config")
    if not isinstance(given, dict):
        return None
    repos = [entry for entry in given.get("repos") or [] if isinstance(entry, dict)
             and isinstance(entry.get("repo"), str) and "/" in entry["repo"]]
    rules = given.get("rules") if isinstance(given.get("rules"), list) else []
    groups = {name: [login for login in logins if isinstance(login, str)] for name, logins in given["groups"].items()
              if isinstance(name, str) and isinstance(logins, list)} if isinstance(given.get("groups"), dict) else {}
    return dict(given, repos=repos, rules=[rule if isinstance(rule, dict) else {} for rule in rules], groups=groups)


def check(request, state_dir=None):
    """(status, {"ok", "rules", "grid"}) for the form a request sends."""
    raw = form(request)
    if raw is None:
        return UNASKED
    try:
        config = prwatch.expand(raw)
    except Exception as failure:                        # a value no Save would take: the page keeps what it showed
        return 200, {"ok": False, "message": f"not checked: {prwatch.one_line(failure, 200)}"}
    return 200, dict(rulemodel.table(config), ok=True)


ROUTES = {("POST", PATH): check}
prwatch.HOST.on("routes", lambda: ROUTES)
