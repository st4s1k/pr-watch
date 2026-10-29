"""Undo last save: what it changes back, and the undo itself.

GET /api/config/undo (preview): each key the undo changes, as the watcher reads it (prwatch.config_changes, the list
settings.log keeps), with its value now and the one it goes back to; which save it undoes (the time of
config.json.bak, and who made that save, from settings.log); and a mark of both files. POST /api/config/rollback
(rollback) puts config.json.bak back through Save's own path, only while that mark still holds, so it applies
exactly what the preview listed.
"""
import hashlib
import json
import os
import re
import sys
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
import prwatch  # noqa: E402
import setup  # noqa: E402
from core import clock  # noqa: E402
from logs import api as logs  # noqa: E402

BY = "dashboard: Undo last save"                       # who an undo's save is, in settings.log
SAID = re.compile(r"^(\S+) config changed: .* \(([^()]*)\)$")   # settings.log: "<stamp> config changed: … (<by>)"
WHO = {"dashboard": "{}", "phone": "{} on the phone"}  # "dashboard: Settings" -> "Settings"
MOVED = re.compile(r"^repos\.(.+) (added|removed)$")    # config_changes' repo that comes or goes
SAME_SAVE = 5                                          # s: the backup and settings.log's line of one save


def files(path):
    """config.json and its backup as bytes, read once (None: not there): the mark and the lists come from these."""
    def read(name):
        try:
            with open(name, "rb") as source:
                return source.read()
        except OSError:
            return None
    return read(path), read(path + ".bak")


def mark(now, backup):
    """Both files in one short text: the rollback refuses once either moved since the preview."""
    digest = hashlib.sha1()
    for text in (now, backup):
        digest.update(b"-" if text is None else b"+" + text)
        digest.update(b"\0")
    return digest.hexdigest()[:16]


def saved_by(state_dir, at):
    """Who made the save at `at` (the backup's time) in Settings' words ("Settings", "Settings on the phone", "Undo
    last save", a script's name), from settings.log's line of that save; None when it does not say."""
    today = clock.clock().astimezone().date()
    days = max(0, (today - at.astimezone().date()).days) + 1   # back to the save's day, which a line before that day's first check ends in
    for line in reversed(logs.read_days(state_dir, prwatch.SETTINGS_LOG, days, today)):
        said = SAID.match(line)
        try:
            near = said and abs((clock.parse_stamp(said.group(1)) - at).total_seconds()) <= SAME_SAVE
        except ValueError:
            near = False
        if near:
            where, _, what = said.group(2).partition(": ")
            return WHO[where].format(what) if what and where in WHO else said.group(2)
    return None


def moved(now, back):
    """The repos the undo takes away and brings back, by name; by owner/name when one name is on both sides (acme/api
    for other/api)."""
    def names(config):
        return {repo["repo"]: repo.get("name") or repo["repo"].split("/")[-1]
                for repo in config.get("repos") or [] if isinstance(repo, dict) and repo.get("repo")}
    one, two = names(now), names(back)
    gone, come = [full for full in one if full not in two], [full for full in two if full not in one]
    both = {one[full] for full in gone} & {two[full] for full in come}
    return [full if one[full] in both else one[full] for full in gone], [full if two[full] in both else two[full] for full in come]


def rows(changes, now, back):
    """config_changes' (key, now, back) as the page's rows, {"key", "now", "back"}; the repos that go or come back
    as one row "repos", with the names on each side (the page shows "+ web, − auth"). phone_access is never one: an
    undo keeps it as it is (only its own switch changes it)."""
    listed = [{"key": key, "now": before, "back": after} for key, before, after in changes
              if not MOVED.match(key) and key != "phone_access"]
    gone, come = moved(now, back)
    return listed + ([{"key": "repos", "now": gone, "back": come}] if gone or come else [])


def preview(state_dir):
    """What Undo last save would do: {"changes", "why" (nothing to undo: why), "at", "by", "mark", "broken" (config.json
    does not read now: the undo puts back the last version that did)}."""
    path = prwatch.config_path()
    now_text, back_text = files(path)
    try:
        previous, at = json.loads(back_text), datetime.fromtimestamp(os.path.getmtime(path + ".bak"), timezone.utc)
    except (TypeError, ValueError, OSError):
        return {"changes": [], "why": "No earlier save to go back to."}
    said = {"at": at.strftime(clock.STAMP), "by": saved_by(state_dir, at), "mark": mark(now_text, back_text)}
    errors, back = setup.validate(previous, remote=False)
    if errors:                                           # the rollback would refuse it: never offered
        field, problem = sorted(errors.items())[0]
        return dict(said, changes=[], why=f"The version before the last save no longer saves: {field}: {problem}.")
    try:
        now = json.loads(now_text) if now_text is not None else {}
    except ValueError:
        return dict(said, changes=[], broken=prwatch.config_broken() or "config.json does not read")
    changes = rows(prwatch.config_changes(now, back, values=True), now, back)
    return dict(said, changes=changes, why=None if changes else "The last save changed nothing that is still different.")


def rollback(request, apply):
    """config.json.bak put back through Save's path (apply: the server's apply_config), only while both files are as
    the preview showed them (its "mark", when the request has one)."""
    now_text, back_text = files(prwatch.config_path())
    if back_text is None:
        return {"ok": False, "message": "no previous version to restore"}
    if (request or {}).get("mark") not in (None, mark(now_text, back_text)):
        return {"ok": False, "message": "Settings changed since Undo opened: nothing restored. Open it again."}
    result = apply(json.loads(back_text), check_only=False, request=request, by=BY)
    result["message"] = "previous config restored" if result["ok"] else "the previous config no longer validates"
    return result
