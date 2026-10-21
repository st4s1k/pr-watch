"""The body of a review's "reviewing" lock (review-status.py pushes it): while the pass runs, one line of words and
the stepper of the six steps, the fold of the questions it checks (lockqa.py) and the workflows' tables
(running_body()); once it ended, one line and the stepper with the fold of what it checked (final_body()), and the card's
finished steps (finished_steps()). The actions stay on the card. Its times say UTC first, the time every reader of the
PR shares."""
from __future__ import annotations

import sys
from datetime import datetime, timezone
from typing import Any, Dict, List, Mapping, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import actions, lockqa, steps as passsteps, stepsfile  # noqa: E402
from reviews.steps import REVIEW_STEPS  # noqa: E402

Steps = Mapping[int, List[Any]]                        # {step: [(kind, what it did, why)]}: actions.per_step()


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


def running_body(current: Optional[int], detail: str, waiting: str, skips: passsteps.Skips, plan: lockqa.Plan,
                 workflows: str, minutes: Optional[int] = None,
                 sources: Optional[Sequence[Dict[str, Any]]] = None) -> str:
    """The lock while the pass runs: the line of words and the stepper (`minutes`: since the pass began, None when not
    known), the fold of the questions so far (`plan`: lockqa.load(); `sources`: refs.status(), for its step 3), the
    workflows' tables (workflows.py), and when it was updated."""
    body = passsteps.headline(current, detail, waiting, skips, minutes)
    checking = lockqa.checked_fold(plan, True, sources) if current is not None else ""
    body += f"\n\n{checking}" if checking else ""
    if workflows:
        name = REVIEW_STEPS[current - 1][0] if current is not None else "Current step"
        body += f"\n\n#### {name}, in detail\n\n" + workflows
    return body + f"\n\nUpdated {utc_time()}."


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


def final_body(status: str, moment: datetime, steps: Steps, began: Mapping[int, int], head: Optional[str] = None,
               comments: Optional[int] = None, sources: Optional[Sequence[Dict[str, Any]]] = None) -> str:
    """One line and the stepper (`head`: the commit reviewed; `comments`: the review's open comments; each left out
    when not known), then the closed fold of what the review checked (lockqa.py; `sources`: refs.status()), none
    without questions."""
    gone = passsteps.final_skips(steps, began, passsteps.skipped(status), comments=comments)
    top = passsteps.finished_head(head, comments, gone, utc_time(moment))
    checked = lockqa.checked_fold(lockqa.load(status), False, sources)
    return f"{top}\n\n{checked}" if checked else top


def finished_steps(status: str, steps: Steps, began: Mapping[int, int],
                   comments: Optional[int] = None) -> Dict[str, Any]:
    """The card's steps of the pass that ended, kept in <status>.steps.json ("finished") until the next pass on the PR:
    steps.finished_card() with "did", every row (actions.finished_did())."""
    return dict(passsteps.finished_card(actions.counts(steps), began, passsteps.skipped(status), comments),
                did=actions.finished_did(steps))
