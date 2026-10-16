"""A ticket's session ends once its PR merged: after each check of the watcher, PR Watch's session on a ticket at step
"pr" whose draft PR merged (prs.py) ends once the merge is older than a review pass's stay-open time (Settings'
auto_review.stay_open_minutes), as a pass's window does. Its window closes, its record is kept "ended" with why
(starts.py), and actions.log says "ABC-11: PR #201 merged: PR Watch's session on it ended". A story whose subtasks wait
for it is left to subtasks.py: the next one takes its session. A PR still open, closed, or GitHub down: nothing."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from settings import api as settings  # noqa: E402
from tickets import pick, prs, start, starts, work  # noqa: E402

WHY = "its PR #{number} merged"                       # the record's "error", and the window's end


def stay_open(config: dict) -> timedelta:
    """A review pass's stay-open time, its default when unset or no number."""
    try:
        return timedelta(minutes=max(0, int((config.get("auto_review") or {})["stay_open_minutes"])))
    except (KeyError, TypeError, ValueError):
        return timedelta(minutes=settings.AUTO_DEFAULTS["stay_open_minutes"])


def merged(host: Host, config: dict, state_dir: str, record: dict) -> dict | None:
    """{"number", "state", "mergedAt"} of the record's ticket's PR once it merged, else None."""
    said = work.record(state_dir, record["key"])
    if said.get("step") != work.PUSH or said.get("stopped"):
        return None
    repo = pick.watched(config, record.get("repo"))
    found = prs.over(host, repo, record["key"], said.get("stepAt") or "") if repo else None
    return found if found and found["state"] == "merged" else None


def end(host: Host, state_dir: str, acts: start.Acts) -> None:
    """Each running session whose ticket's PR merged its stay-open time ago or more ends; one line each."""
    config, now = start.config_of(host, state_dir), host.clock()
    stay = stay_open(config)
    for story, record in starts.kept(state_dir).items():
        if record.get("state") != "started" or record.get("waiting") or not record.get("key"):
            continue
        found = merged(host, config, state_dir, record)
        at = _merged_at(found) if found else None
        if not found or (at and now < at + stay):
            continue
        why = WHY.format(number=found["number"])
        if starts.settle(state_dir, story, record, dict(record, state="ended", error=why,
                                                        at=now.strftime(clock.STAMP))):
            acts.close(config, record, why)
            host.log(state_dir, f"{record['key']}: PR #{found['number']} merged: PR Watch's session on it ended")


def _merged_at(found: dict) -> datetime | None:
    """When GitHub says the PR merged; None with no time it can read: it ends now."""
    try:
        return clock.parse_stamp(found.get("mergedAt") or "")
    except ValueError:
        return None
