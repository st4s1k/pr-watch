"""GET /api/config: what Settings draws as it opens. config.json as written (None while it does not read: Settings
says why, with Undo last save), the state folder (core/home.py: no setting), every key's default, the rules Save applies, with each "Default" choice of Model per
review saying what it is (bin/reviews/claudedefaults.py), and what config.json breaks of them, marked red at once.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import settings.api as settings_api  # noqa: E402
import setup  # noqa: E402


def problems(raw):
    """What Settings marks red when it opens: config.json checked as Save checks it, GitHub not asked. {} for a
    shape Settings never writes (the Errors panel's Config line names it)."""
    try:
        return setup.validate(raw, remote=False)[0] if isinstance(raw, dict) else {}
    except Exception:
        return {}


def own(config):
    """Claude Code's own model in words and the effort each model runs at (bin/reviews/); {} when its files
    cannot be read: Settings still opens, its Default choices then say "Claude Code's"."""
    try:
        return reviews.claude_defaults(config)
    except Exception:
        return {}


def answer(config):
    """The answer; config: the settings in force (the server's settings_now())."""
    path, broken = prwatch.config_path(), prwatch.config_broken()   # broken: a typo by hand
    raw = prwatch.read_raw() if os.path.exists(path) and not broken else None
    return {"config": prwatch.hours_moved(settings_api.switches_moved(raw)), "broken": broken, "path": path, "home": os.path.expanduser("~"),
            "stateDir": config["state_dir"], "hasBackup": os.path.exists(path + ".bak"), "defaults": setup.page_defaults(raw),
            "rules": dict(setup.RULES, **reviews.model_rules(settings_api.one_of, own(config))),
            "rowRules": settings_api.ROW_RULES, "permissionRules": setup.rules(config), "errors": problems(raw)}
