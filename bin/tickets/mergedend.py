"""A ticket's session ends once its PR merged: after each check of the watcher, PR Watch's session on a ticket at step
"pr" whose draft PR merged (prs.py) ends once the merge is older than a review pass's stay-open time (Settings'
auto_review.stay_open_minutes), as a pass's window does. Its window closes, its record is kept "ended" with why
(starts.py), and actions.log says "ABC-11: PR #201 merged: PR Watch's session on it ended". A story whose subtasks wait
for it (subtasks.waits(): one in its line, or one assigned to you since that waits for its sprint or the working hours)
is left to subtasks.py: the next one takes its session. So is a ticket whose session owes the delivery after the merge
(finish.owed(): it ends once the session says `step <KEY> done`, or finish.py gave up). A PR still open, closed, or
GitHub down: nothing.

A story built as itself has no PR of its own: its session ends once every subtask's PR merged or closed (at least one
merged; finish.json), nothing is asked of you and no delivery is owed (story_merged()). The record then says
"delivered", so My tickets' row can say "3 PRs merged" (own.py).

Why: on 2026-10-22 a story whose subtask PRs #109 to #111 had all merged stayed on My PRs with no PR for good."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from settings import api as settings  # noqa: E402
from tickets import finish, prs, read, start, starts, storywork, subtasks, work  # noqa: E402

WHY = "its PR #{number} merged"                       # the record's "error", and the window's end
STORY_WHY = "its PRs {numbers} merged"                 # the same, for a story built as itself


def stay_open(config: dict) -> timedelta:
    """A review pass's stay-open time, its default when unset or no number."""
    try:
        return timedelta(minutes=max(0, int((config.get("auto_review") or {})["stay_open_minutes"])))
    except (KeyError, TypeError, ValueError):
        return timedelta(minutes=settings.AUTO_DEFAULTS["stay_open_minutes"])


def merged(config: dict, state_dir: str, record: dict, reads: prs.Reads) -> dict | None:
    """{"number", "state", "mergedAt"} of the record's ticket's PR once it merged, else None. reads: this check's looks
    at GitHub."""
    found = subtasks.pr_over(config, state_dir, record, reads)
    return found if found and found["state"] == "merged" else None


def story_merged(state_dir: str, story: str, record: dict) -> dict | None:
    """{"number", "state", "mergedAt", "numbers"} of a story built as itself once each of its subtasks' PRs merged or
    closed (finish.json, finish.merges()) or its step is done, and one at least merged: "number" and "mergedAt" are the last merge's,
    "numbers" every merge's in the subtasks' order. None for any other record, or while a subtask is not over."""
    subtasks = record.get("subtasks") or []
    if record.get("key") != story or not subtasks:
        return None
    data, kept, merged = finish.merges(state_dir), finish.kept(state_dir), []
    for key in subtasks:
        entry = data.get(key) or kept.get(key) or {}
        if entry.get("story") not in (story, None) and not work.record(state_dir, key).get("step") == work.DONE:
            return None                                   # an entry of another story's: not this subtask's PR
        if entry.get("merged"):
            merged.append(entry["merged"])
        elif not entry.get("over") and work.record(state_dir, key).get("step") != work.DONE:
            return None
    if not merged:
        return None
    last = max(merged, key=lambda one: one.get("at") or "")
    return {"number": last["number"], "state": "merged", "mergedAt": last.get("at"),
            "numbers": [one["number"] for one in merged]}


def end(host: Host, state_dir: str, acts: start.Acts, reads: prs.Reads | None = None) -> None:
    """Each running session whose ticket's PR merged its stay-open time ago or more ends, unless a subtask of yours
    waits for it, or (a story) something is asked or a delivery is owed; one line each. reads: this check's looks at
    GitHub (prs.Reads), shared with subtasks.follow()."""
    config, now, reads = start.config_of(host, state_dir), host.clock(), reads or prs.Reads(host)
    kept, worked, stay = read.kept(state_dir), work.worked(state_dir), stay_open(config)
    for story, record in starts.kept(state_dir).items():
        if record.get("state") != "started" or not record.get("key") or subtasks.waits(kept, story, record, worked) \
                or any(finish.owed(config, state_dir, key) for key in [record["key"], *(record.get("subtasks") or [])]):
            continue
        whole = story_merged(state_dir, story, record)
        if whole and storywork.asking(storywork.said(state_dir, story, record), record["key"]):
            continue
        found = whole or merged(config, state_dir, record, reads)
        at = _merged_at(found) if found else None
        if not found or (at and now < at + stay):
            continue
        numbers = ", ".join(f"#{number}" for number in found["numbers"]) if whole else ""
        why = STORY_WHY.format(numbers=numbers) if whole else WHY.format(number=found["number"])
        ended = dict(record, state="ended", error=why, at=now.strftime(clock.STAMP),
                     **({"delivered": True} if whole else {}))
        if starts.settle(state_dir, story, record, ended):
            acts.close(config, record, why)
            host.log(state_dir, f"{record['key']}: " + (f"PRs {numbers}" if whole else f"PR #{found['number']}")
                     + " merged: PR Watch's session on it ended")


def _merged_at(found: dict) -> datetime | None:
    """When GitHub says the PR merged; None with no time it can read: it ends now."""
    try:
        return clock.parse_stamp(found.get("mergedAt") or "")
    except ValueError:
        return None
