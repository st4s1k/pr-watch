"""The body of a review's "reviewing" lock (review-status.py pushes it): while the pass runs, the step, a bar, the six
steps' table, the folded "What the review did" and the workflows' tables (running_body()); once it ended, one line with
the rest folded (final_body()), and the card's finished steps (finished_steps()). Within GitHub's size limit: fewer
rows per step when it would be over. Its times say UTC first, the time every reader of the PR shares."""
from __future__ import annotations

import sys
from datetime import datetime, timezone
from typing import Any, Callable, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import actions, steps as passsteps, stepsfile  # noqa: E402
from reviews.steps import DONE, REVIEW_STEPS, plural  # noqa: E402

BODY_LIMIT = 60000                                     # GitHub refuses a review body over 65536 characters
Steps = Mapping[int, List[Any]]                        # {step: [(kind, what it did, why)]}: actions.per_step()


def within_limit(build: Callable[[int], str]) -> str:
    """build(limit) at the most rows per step that keeps the body within GitHub's size limit."""
    body = ""
    for limit in (actions.MAX_ROWS, 6, 1):
        body = build(limit)
        if len(body) <= BODY_LIMIT:
            return body
    return body


def utc_time(moment: Optional[datetime] = None) -> str:
    """"08:57 UTC (11:57 GMT+3)": UTC, the time every reader of the PR shares (the dashboard reads the "Updated HH:MM
    UTC" part back), then the same moment on this Mac's clock. UTC alone when the Mac runs on UTC."""
    moment = moment or datetime.now(timezone.utc)
    local = moment.astimezone()
    offset = local.utcoffset()
    minutes = int(offset.total_seconds() // 60) if offset else 0
    if not minutes:
        return f"{moment:%H:%M} UTC"
    hours, rest = divmod(abs(minutes), 60)
    return f"{moment:%H:%M} UTC ({local:%H:%M} GMT{'+' if minutes > 0 else '-'}{hours}{f':{rest:02d}' if rest else ''})"


def running_body(current: Optional[int], detail: str, waiting: str, skips: passsteps.Skips, steps: Steps,
                 workflows: str) -> str:
    """The lock while the pass runs: the headline, the six steps with their counts and the folded "What the review
    did" (`steps`, the session log's actions so far), the workflows' tables (workflows.py), and when it was updated."""
    def build(limit: int) -> str:
        body = passsteps.headline(current, detail, waiting, skips)
        if current is not None:
            body += "\n\n" + passsteps.steps_table(current, steps, skips)
            done = actions.actions_fold(steps, current, limit)
            body += f"\n\n{done}" if done else ""
        if workflows:
            name = REVIEW_STEPS[current - 1][0] if current is not None else "Current step"
            body += f"\n\n#### {name}, in detail\n\n" + workflows
        return body + f"\n\nUpdated {utc_time()}."
    return within_limit(build)


def final_steps(status: str, transcript: Optional[str]) -> Tuple[Dict[int, List[Any]], Dict[int, int]]:
    """(actions per step, where each step began) of the pass that ends: the loop's saved starts, the session's log."""
    began = stepsfile.load_starts(status, transcript)
    saved = bool(began)                     # no saved step starts: which step an action was in is not known
    log = actions.SessionLog(transcript)
    calls_now = log.calls()
    try:
        current, _, _ = passsteps.read(status)   # the step the session is on now, even if the loop missed it
        if current is not None and current not in began:
            began[current] = calls_now
    except OSError:
        pass
    return (actions.per_step(log.listed, began, log.refused) if transcript and saved else {}), began


def final_body(status: str, moment: datetime, steps: Steps, began: Mapping[int, int]) -> str:
    """One line, the rest folded: the steps table, and under it the folded "What the review did"."""
    table, skipped = passsteps.final_table(steps, began, passsteps.skipped(status))
    total = sum(len(done) for done in steps.values())
    summary = f"<b>Steps and what the review did</b> ({plural(total, 'action')})" if total else "<b>Steps</b>"
    head = f"### {DONE} reviewed: {passsteps.done_words(skipped)} · Finished {utc_time(moment)}\n\n"
    return within_limit(lambda limit: head + actions.fold(summary, table + (
        f"\n\n{actions.actions_fold(steps, None, limit)}" if total else "")))


def finished_steps(status: str, steps: Steps, began: Mapping[int, int]) -> Dict[str, Any]:
    """The card's steps of the pass that ended, kept in <status>.steps.json ("finished") until the next pass on the PR:
    steps.finished_card() with "did", every row (actions.finished_did())."""
    return dict(passsteps.finished_card(actions.counts(steps), began, passsteps.skipped(status)),
                did=actions.finished_did(steps))
