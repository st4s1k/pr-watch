"""What a reviewing card says of a pass this Mac runs, read from the files its lock is made of, never from GitHub: the
status file (bin/reviewsteps.py) and <status>.steps.json, which review-status.py keeps (bin/passloop.py starts it).
While the pass runs: its step, detail and action count, the six steps each with its state and count, and what the
review did (progress()); once it ended, the same steps with every row and when it ran (reviewed()), until the next
pass on the PR."""
import json
import os
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import reviewsteps  # noqa: E402

STATES = ("done", "working", "waiting", "skipped")


def saved(status):
    """<status>.steps.json, {} without it or when it does not read (written while read, or not ours)."""
    try:
        with open(status + ".steps.json") as source:
            found = json.load(source)
        return found if isinstance(found, dict) else {}
    except (OSError, ValueError):
        return {}


def counts(shown):
    """{step: actions} the lock shows ("shown"'s counts); {} for one that does not read."""
    found = shown.get("counts") if isinstance(shown, dict) else None
    return {int(step): count for step, count in (found.items() if isinstance(found, dict) else ())
            if str(step).isdigit() and isinstance(count, int) and not isinstance(count, bool)}


def did(rows):
    """"What the review did": [[step, what it did, why, ×]], a finished pass's with its kind after
    (reviewactions.finished_did()), each row checked (a file written by hand is not trusted)."""
    return [list(row) for row in rows if isinstance(row, list) and len(row) in (4, 5)
            and all(isinstance(cell, str) for cell in row[:3] + row[4:]) and isinstance(row[3], int)
            and not isinstance(row[3], bool)] if isinstance(rows, list) else []


def steps(listed):
    """The card's steps of a saved list, each checked; [] unless all six read."""
    keys = ("name", "what", "state", "why", "actions")
    good = isinstance(listed, list) and len(listed) == len(reviewsteps.REVIEW_STEPS) and all(
        isinstance(step, dict) and step.get("state") in STATES and isinstance(step.get("name"), str) for step in listed)
    return [{key: step.get(key) for key in keys} for step in listed] if good else []


def progress(status):
    """What a running pass's lock says: reviewsteps.card() with actions (the running step's count the lock shows, or
    None), steps (reviewsteps.card_steps(), the running step's count only when the lock has it), did and changedAt
    (when the status file or the lock last changed here); None before the pass wrote its status file, or while it is
    half written."""
    try:                                                  # written while read, or gone at a new pass: nothing shown
        said = reviewsteps.card(status)
        changed = os.path.getmtime(status)
        shown = saved(status).get("shown")
        if isinstance(shown, dict):
            changed = max(changed, os.path.getmtime(status + ".steps.json"))
    except (OSError, ValueError):
        return None
    if not said:
        return None
    count = shown.get("actions") if isinstance(shown, dict) and shown.get("step") == said["step"] else None
    count = count if isinstance(count, int) and said["step"] is not None else None
    known = {step: actions for step, actions in counts(shown).items() if step != said["step"] or count is not None}
    return dict(said, actions=count, steps=reviewsteps.card_steps(said["step"], known, reviewsteps.skipped(status)),
                did=did(shown.get("did") if isinstance(shown, dict) else None),
                changedAt=datetime.fromtimestamp(changed, timezone.utc).strftime(prwatch.STAMP))


def reviewed(status, record=None):
    """The finished steps of the PR's last pass here, {steps, title, did}, saved by review-status.py --final, with
    when it ran and what it read from its session's record (sessions.json or past.json): startedAt, endedAt (None
    for an end not written), head (7 characters, or None); None without them (a pass stopped before its end, or none
    yet)."""
    finished, record = saved(status).get("finished"), record or {}
    listed = steps(finished.get("steps")) if isinstance(finished, dict) else []
    if not listed or not isinstance(finished.get("title"), str):
        return None
    return {"steps": listed, "title": finished["title"], "did": did(finished.get("did")),
            "startedAt": record.get("startedAt"), "endedAt": record.get("passEndedAt"),
            "head": str(record.get("head") or "")[:7] or None}
