"""A ticket's session ends once its PR merged: after each check of the watcher, PR Watch's session on a ticket at step
"pr" whose draft PR merged (prs.py) ends once the merge is older than a review pass's stay-open time (Settings'
auto_review.stay_open_minutes), as a pass's window does. Its window closes, its record is kept "ended" with why
(starts.py), and actions.log says "ABC-11: PR #201 merged: PR Watch's session on it ended". A story whose subtasks wait
for it (subtasks.waits(): one in its line, or one assigned to you since that waits for its sprint or the working hours)
is left to subtasks.py: the next one takes its session. So is a ticket whose session owes the delivery after the merge
(finish.owed(): it ends once the session says `step <KEY> done`, or finish.py gave up). A PR still open, closed, or
GitHub down: nothing.

A story built as itself has no PR of its own: its session ends once its steps say it is done (every subtask Done in Jira,
its PR merged or closed, at least one merged: finish.py, states.py), nothing is asked of you and no delivery is owed
(story_delivered()). The record then says "delivered", so My tickets' row can say "3 PRs merged" (own.py).

Why: on 2026-10-22 a story whose subtask PRs #109 to #111 had all merged stayed on My PRs with no PR for good."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from core.statemachine import CHECK  # noqa: E402
from settings import api as settings  # noqa: E402
from tickets import finish, prs, read, shadow, start, starts, states, storywork, subtasks, work  # noqa: E402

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


def story_delivered(state_dir: str, story: str, record: dict) -> dict | None:
    """{"numbers", "mergedAt"} of a story built as itself once its steps say it is done with PRs delivered (finish.py,
    states.py): "numbers" every merged PR's in the subtasks' order, "mergedAt" when the story moved to done. None for any
    other record, or while the story is not done. The story's state is seen here first: shadow.py runs after this."""
    if record.get("key") != story or not record.get("subtasks"):
        return None
    shadow.ticket(state_dir, story, CHECK)
    kept = states.step_entry(state_dir, story)
    if kept.get("state") != "done" or not kept.get("delivered"):
        return None
    return {"numbers": kept["delivered"]["merged"], "mergedAt": kept["at"]}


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
        whole = story_delivered(state_dir, story, record)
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
