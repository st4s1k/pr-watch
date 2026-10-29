"""The look the pages keep: <state_dir>/ui.json (not config.json: a look, not a setting): the theme, `motion`
(Reduce animations), `sideWidth` and the release What's new last showed
(whatsNewSeen: bin/updates/whatsnew.py, through bin/updatetop.py).

The page's own storage belongs to its address, http://127.0.0.1:<port>: a server on another port would start with
none of it. So all are kept here; the theme and the motion go into every page the server serves, before it paints.
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402

KEYS = {"theme": re.compile(r"[a-z]{1,24}"),            # the page knows the themes; here only their shape
        "motion": re.compile(r"reduce|full"),            # Reduce animations: on, or off over macOS's own
        "sideWidth": re.compile(r"\d{1,4}"),             # the side column's width in px, left by its resize handle (ui/sidegrip/)
        "whatsNewSeen": re.compile(r"[\w.+-]{1,40}")}    # a version: v1.2.0, a checkout's v1.2.0+3 or a commit


FILE = "ui.json"


def path(state_dir):
    return os.path.join(state_dir, FILE)


def read(state_dir):
    """{"theme": "cosmic"}: the known keys of ui.json whose value has their shape; {} when there is none."""
    try:
        with open(path(state_dir), encoding="utf-8") as source:
            saved = json.load(source)
    except (OSError, ValueError):
        return {}
    if not isinstance(saved, dict):
        return {}
    return {key: value for key, value in saved.items()
            if key in KEYS and isinstance(value, str) and KEYS[key].fullmatch(value)}


def save(state_dir, request):
    """POST /api/ui {"theme": "cosmic"}: the keys given, kept with the others in ui.json (mode 600)."""
    given = {key: request[key] for key in KEYS if key in request}
    wrong = [key for key, value in given.items() if not isinstance(value, str) or not KEYS[key].fullmatch(value)]
    if not given or wrong:
        return {"ok": False, "message": f"not kept: {', '.join(wrong) or 'nothing given'}"}
    ui = dict(read(state_dir), **given)
    os.makedirs(state_dir, exist_ok=True)
    old = os.umask(0o077)
    try:
        prwatch.write_json(path(state_dir), ui)
        os.chmod(path(state_dir), 0o600)
    finally:
        os.umask(old)
    return {"ok": True, "ui": ui}
