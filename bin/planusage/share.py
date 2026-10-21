"""PR Watch's share of your plan, in %: its sessions' units (core/sessionfile.py) since the plan's last reset, over the
units one % of the plan costs on this Mac. That number is learned from a reading of 10 % or more: all the units of the
Claude Code logs here since the period's start, over the %. Kept in <state_dir>/usage/perpoint.json."""
import glob
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, sessionfile  # noqa: E402
from health import api as health  # noqa: E402
from planusage import times  # noqa: E402
from reviews import api as reviews  # noqa: E402

FILE = os.path.join("usage", "perpoint.json")
LENGTHS = {"week": timedelta(days=7), "window": timedelta(hours=5)}
LEAST = 10.0                                           # a reading below this teaches nothing: its % is too coarse
OTHER = "other"                                        # a pass of no kind Settings lists (Auto-fix, tickets)
OTHER_LABEL = "Auto-fix and tickets"


def learned(state_dir):
    """{"week": units a %, "window": units a %}, each None until a reading of 10 % or more taught it."""
    found = files.read_json(os.path.join(state_dir, FILE))
    return {name: found.get(name) for name in LENGTHS}


def period_start(reading, name):
    """When the period of `name` ("week" or "window") the reading is in began; None when its reset is not known (the
    window of a plan idle for 5 hours has none)."""
    reset = reading.get(f"{name}_reset")
    return times.moment(reset) - LENGTHS[name] if reset else None


def claude_logs(since):
    """Every Claude Code log here (all projects) written since the datetime `since`."""
    return [path for path in glob.glob(os.path.join(glob.escape(health.claude_dir()), "projects", "*", "*.jsonl"))
            if os.path.getmtime(path) >= since.timestamp()]


def learn(state_dir, reading):
    """Learns the units a % costs from `reading`, for each period at 10 % or more; returns what is learned now."""
    found = learned(state_dir)
    for name in LENGTHS:
        start = period_start(reading, name)
        if start and reading[name] >= LEAST:
            here = sessionfile.units_since(claude_logs(start), times.stamp(start))
            if here > 0:
                found[name] = here / reading[name]
    files.write_json(os.path.join(state_dir, FILE), found)
    return found


def logged(config):
    """[(row, log path)] of PR Watch's passes (sessions.log, each once) that have a Claude Code log here. Walks the
    whole session history: once an answer."""
    found = []
    for row in reviews.each_pass_once(reviews.session_book(config)):
        path = health.transcript(row["session"]) if row.get("session") else None
        if path:
            found.append((row, path))
    return found


def kind_key(kind):
    """The kind a pass counts under: its own when Settings lists it, else OTHER (Auto-fix's, one with no kind)."""
    return kind if kind in dict(reviews.SESSION_KINDS) else OTHER


def open_passes(config):
    """[(record, log path)] of the passes that run now (sessions.json, no end yet) that have a log here."""
    found = []
    for record in files.read_json(os.path.join(config["state_dir"], "background", "sessions.json")).values():
        path = health.transcript(record["session"]) if isinstance(record, dict) and record.get("session") \
            and not record.get("passEndedAt") and record.get("startedAt") else None
        if path:
            found.append((record, path))
    return found


def used(passes, since):
    """[(row, units)] of `passes` (logged()) whose log has replies since `since` (a stamp)."""
    floor, found = times.moment(since).timestamp(), []
    for row, path in passes:
        try:
            fresh = os.path.getmtime(path) >= floor   # an older log has no reply since
        except OSError:
            continue
        units = sessionfile.units_since([path], since) if fresh else 0
        if units > 0:
            found.append((row, units))
    return found


def average_minutes(passes, since):
    """How long a pass of PR Watch's took in the last 7 days, in minutes: the mean of its ended ones since `since` (a
    stamp); None with none."""
    spans = [(times.moment(row["endedAt"]) - times.moment(row["startedAt"])).total_seconds() / 60
             for row, _ in passes if row.get("endedAt") and row.get("startedAt") and row["endedAt"] >= since]
    return sum(spans) / len(spans) if spans else None


def units_of(path, since):
    """The units of the log at `path` from `since` (a stamp) on."""
    return sessionfile.units_since([path], since)


def total(passes, since):
    """The units of all PR Watch's passes since `since`."""
    return sum(units for _, units in used(passes, since))


def by_kind(passes, since):
    """[{"kind", "label", "passes", "models" (in words), "units"}] one per kind with replies since `since`, in
    Settings' order of kinds, the passes of no such kind last."""
    kinds = dict(reviews.SESSION_KINDS)
    rows = {}
    for row, units in used(passes, since):
        kind = kind_key(row.get("kind"))
        found = rows.setdefault(kind, {"kind": kind, "label": kinds.get(kind, OTHER_LABEL), "passes": 0, "models": [],
                                       "units": 0})
        word = reviews.model_word({"model": row.get("model"), "effort": row.get("effort")}).split(" · ")[0]
        found["passes"] += 1
        found["units"] += units
        if word and word not in found["models"]:
            found["models"].append(word)
    order = [kind for kind, _ in reviews.SESSION_KINDS] + [OTHER]
    return [rows[kind] for kind in order if kind in rows]
