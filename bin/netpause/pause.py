"""The pause's file, <state_dir>/paused.json: while paused {"since", "triedAt" (the last health check), "sinceAwake"
(the Mac's awake clock at its start), "waitingFor" (["GitHub"], ["Claude"] or both), "groups" (the records it stands
for: one per place it cannot reach), "held" (those records' fields, kept until the pause is SHOWN_AFTER old)};
between two pauses "pausedAwake", the awake seconds of the pauses so far (a review's time limit leaves them out),
"endedAt", when the last one ended, and "lastSince", when it began."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402

FILE = "paused.json"
EVERY = float(os.environ.get("PR_WATCH_PAUSE_SECONDS") or 30)   # the health check while paused: it costs a gh call
SHOWN_AFTER = 60                                       # seconds: a shorter drop shows nothing (the maintainer, 2026-10-15)


def path(state_dir):
    return os.path.join(state_dir, FILE)


def read(state_dir):
    try:
        with open(path(state_dir)) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return {}
    return found if isinstance(found, dict) else {}


def on(state_dir):
    return bool(read(state_dir).get("since"))


def current(state_dir):
    """{"since", "waitingFor"} while paused, else None."""
    return said(read(state_dir))


def said(found):
    return {"since": found["since"], "waitingFor": list(found.get("waitingFor") or [])} if found.get("since") else None


def age(found, now):
    """The seconds since the pause in `found` began, None when there is none."""
    return clock.since(found.get("since"), now) if found.get("since") else None


def shown(state_dir, now):
    """{"since", "waitingFor"} once the pause is SHOWN_AFTER old, else None: a shorter drop shows nothing. The
    maintainer, 2026-10-15: "AGAIN I just got my laptop out of the backpack"."""
    found = read(state_dir)
    return said(found) if (age(found, now) or 0) >= SHOWN_AFTER else None


def unseen(state_dir, now, checked_at):
    """True while a drop shows nothing: the pause is under SHOWN_AFTER old, or the last one ended before it was and no
    check finished since its end (checked_at: when the last check finished). Its failures stay off the page."""
    found = read(state_dir)
    if found.get("since"):
        return (age(found, now) or 0) < SHOWN_AFTER
    ended_at, began = found.get("endedAt"), found.get("lastSince")
    if not ended_at or not began or (checked_at or "") > ended_at:
        return False
    return (clock.since(began, clock.parse_stamp(ended_at)) or 0) < SHOWN_AFTER


def change(state_dir, edit):
    """edit(found) under the file's lock; the file is written when it returns True."""
    with files.locked(path(state_dir)):
        found = read(state_dir)
        if edit(found):
            files.write_json(path(state_dir), found)


def begin(state_dir, what, group, at):
    """Pauses at `at` (a stamp), or adds `what` ("GitHub" or "Claude") to what the pause waits for. group: the record of
    the failure ("offline:<host>"). Returns (began: this started the pause, first: the group is new in it)."""
    said = {}

    def edit(found):
        began = not found.get("since")
        if began:
            found.update(since=at, triedAt=at, sinceAwake=clock.awake(), waitingFor=[], groups=[])
        first = group not in found["groups"]
        changed = began or first or what not in found["waitingFor"]
        found["waitingFor"] += [] if what in found["waitingFor"] else [what]
        found["groups"] += [group] if first else []
        said.update(began=began, first=first)
        return changed
    change(state_dir, edit)
    return said["began"], said["first"]


def hold(state_dir, record):
    """Keeps a record's fields until the pause is SHOWN_AFTER old (take_held)."""
    def edit(found):
        if not found.get("since"):
            return False
        found["held"] = list(found.get("held") or []) + [record]
        return True
    change(state_dir, edit)


def take_held(state_dir, now):
    """The records held (hold), once the pause is SHOWN_AFTER old: each given once. Else none."""
    said = {"held": []}

    def edit(found):
        if not found.get("held") or (age(found, now) or 0) < SHOWN_AFTER:
            return False
        said["held"] = found.pop("held")
        return True
    change(state_dir, edit)
    return said["held"]


def due(state_dir, now):
    """True while paused when the last health check is EVERY seconds old: the next one is due."""
    found = read(state_dir)
    if not found.get("since"):
        return False
    try:
        return (now - clock.parse_stamp(found.get("triedAt") or found["since"])).total_seconds() >= EVERY
    except ValueError:
        return True


def tried(state_dir, at, failing):
    """A health check at `at` that found `failing` (what did not answer, never empty: an empty one ends the pause)."""
    def edit(found):
        if not found.get("since"):
            return False
        found.update(triedAt=at, waitingFor=list(failing))
        return True
    change(state_dir, edit)


def end(state_dir, at):
    """Ends the pause at `at` (a stamp); its awake seconds join pausedAwake, and the records it still held go. Returns
    what it was ({since, waitingFor, groups}), None when there was none."""
    said = {}

    def edit(found):
        if not found.get("since"):
            return False
        said["was"] = {key: found.get(key) for key in ("since", "waitingFor", "groups")}
        total = paused_awake_of(found)
        found.clear()
        found.update(pausedAwake=total, endedAt=at, lastSince=said["was"]["since"])
        return True
    change(state_dir, edit)
    return said.get("was")


def ended(state_dir):
    """When the last pause ended (a stamp), None while paused or before any."""
    found = read(state_dir)
    return None if found.get("since") else found.get("endedAt")


def paused_awake(state_dir):
    """The awake seconds PR Watch spent paused, every pause so far and the one going on."""
    return paused_awake_of(read(state_dir))


def paused_awake_of(found):
    total = float(found.get("pausedAwake") or 0)
    if found.get("since"):                             # a Mac started again since: its awake clock began again at 0
        total += max(0.0, clock.awake() - float(found.get("sinceAwake") or 0))
    return total
