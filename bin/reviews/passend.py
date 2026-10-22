"""A pass's end: its session says so (`watch-prs.py release` and end-pass call ended(); a private pass's self-start
calls begun() as it begins; each move is a line of its state table, passstates.py), or the turn ends it (turn.py: a stop, its time limit, a session that died), and then its
claim is released and its lock dismissed and folded away (end_pass()). The claims are the watcher's files; the lock's
removal and what it put back are the top's (take_off_lock(), bin/stoppedlock.py)."""
from __future__ import annotations

import contextlib
import os
import sys
from datetime import datetime
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.files import locked  # noqa: E402
from core.github import pr_url  # noqa: E402
from core.log import one_line  # noqa: E402
from myprs import api as myprs  # noqa: E402
from reviews import jobwait, passloop, passstates, records, runs, startsoon  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from reviews.top import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402


def claims_of(top: Top, config: Dict[str, Any], session: str) -> List[str]:
    """The claim files of one session."""
    folder = top.claims_dir(config)
    paths = [os.path.join(folder, name) for name in sorted(os.listdir(folder))] if os.path.isdir(folder) else []
    return [path for path in paths if records.load(path, {}).get("session") == session]


def release_claims(top: Top, config: Dict[str, Any], session: str) -> None:
    """Drops the claims of one session (what `watch-prs.py release` does, for a session that can no longer)."""
    with locked(top.claims_dir(config)):                 # the lock watch-prs.py claim and release take
        for path in claims_of(top, config, session):
            os.remove(path)


def claimed_head(top: Top, config: Dict[str, Any], record: Dict[str, Any]) -> Optional[str]:
    """The head a pass reviews: its record's, else the one its claim holds."""
    return record.get("head") or next((held["head"] for held in (records.load(path, {}) for path in
                                                                   claims_of(top, config, record["session"]))
                                       if held.get("head")), None)


def pass_moved(config: Dict[str, Any], record: Dict[str, Any], head: Optional[str], to: str, by: str) -> None:
    """A pass `record` moved to `to` in its state table: a short pass in PASS, a review of `head` in REVIEW."""
    kind = shortpasses.kind(record)
    if kind:
        passstates.short(config["state_dir"], record["repo"], record["pr"], kind, to, by)
    else:
        passstates.review(config["state_dir"], record["repo"], record["pr"], head, to, by)


def end_pass(top: Top, config: Dict[str, Any], record: Dict[str, Any], why: str) -> str:
    """After a pass was stopped or its session died: its claim released, its lock dismissed and folded away (as the
    skill's own end would), our approval it dropped put back (the top's take_off_lock()). Not the lock when another
    session has claimed the PR since (e.g. one you opened after this one died): that session's lock is the one on it.
    A private review has none of these: its steps stop. Returns a note for the log ("" when all worked and nothing was
    put back). A short pass holds none either. A pass that had not ended is saved as a stopped run (runs.py) first,
    while its status file is still there."""
    if not record.get("passEndedAt"):
        pass_moved(config, record, claimed_head(top, config, record), "stopped", passstates.APP)   # before its claim goes
        runs.save_end(config, record, stopped=True, now=top.clock())
    if shortpasses.kind(record):
        return ""
    if record.get("private"):                             # the loop of its steps only (self-start's)
        passloop.stop(records.home(config, record["name"], "status"))
        return ""
    release_claims(top, config, record["session"])
    other = top.live_claims(config).get((record["repo"], int(record["pr"])))
    if other:
        return f" (lock kept: session {str(other.get('session'))[:8]} reviews it)"
    passloop.stop(records.home(config, record["name"], "status"))   # the same file for every pass on the PR: not
                                                             # before this; start-pass's loop is detached: tmux going
                                                             # does not stop it
    repo = repo_of(config, record)
    if repo is None:
        return ""
    try:
        problem, back = top.take_off_lock(config, repo, record["pr"], why)
    except Exception as failure:
        problem, back = one_line(failure, 160), ""
    if problem:                                           # it blocks the merge until someone dismisses it
        top.report(top.SOURCE, "error", f"{repo['name']} PR {record['pr']}: reviewing lock not dismissed: {problem}",
                   fix_hint=f"It blocks the merge: dismiss that review on the PR (the link), as {repo['me']}.",
                   link=pr_url(repo, int(record["pr"])), state_dir=config["state_dir"], repo=repo["name"])
        return f" (lock not dismissed: {problem})"
    problem = top.fold_finished(repo, int(record["pr"]), top.SOURCE, config["state_dir"])[1]
    return "".join(f" ({said})" for said in (back, problem) if said)


def repo_of(config: Dict[str, Any], record: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """The config's entry of a session's repo, or None (removed from the config since)."""
    return next((entry for entry in config["repos"] if entry["name"] == record["repo"]), None)


def ended(top: Top, config: Dict[str, Any], session: str, now: Optional[datetime] = None,
          head: Optional[str] = None) -> None:
    """`watch-prs.py release` calls this: when `session` is a background session, its pass is over, and its window
    stays open for questions. head: the one its claim held (what a reopened session says it reviewed). A private
    pass's findings go to Activity's numbers (the top's record_found()); its run is saved (runs.py). Then, also for a
    pass run by hand, an update that waited for the pass tries now (jobwait.ended())."""
    path, over = records.home(config, "sessions.json"), None
    with locked(path) if os.path.exists(path + ".lock") else contextlib.nullcontext():   # none: no session started yet
        sessions = records.load(path, {})
        for record in sessions.values():
            if record.get("session") == session and not record.get("passEndedAt"):
                record["passEndedAt"], over = stamp(now or top.clock()), record
                if head:
                    record["head"] = head
                top.save_sessions(config, sessions)
                startsoon.freed(config, queue=top.queue_of(record))   # its worker takes the next (between checks)
                break
    if over:
        pass_moved(config, over, over.get("head"), "ended", passstates.SESSION)
        runs.save_end(config, over)
    if over and over.get("private") and not shortpasses.kind(over):
        top.record_found(config, over)
    jobwait.ended(top, config)


def begun(top: Top, config: Dict[str, Any], session: str) -> None:
    """`watch-prs.py self-start` calls this: a private pass has begun (it holds no claim to say so)."""
    path = records.home(config, "sessions.json")
    if not os.path.exists(path + ".lock"):
        return
    with locked(path):
        sessions = records.load(path, {})
        for record in sessions.values():
            if record.get("session") == session and not record.get("begun"):
                record["begun"] = stamp(top.clock())
                if shortpasses.kind(record):              # a short pass: no head of a private review to read
                    top.save_sessions(config, sessions)
                    return
                read = records.load(top.start_path(config, record["repo"], record["pr"], ""), {})   # self-start's,
                record.update({key: read[key] for key in ("head", "text") if read.get(key)})   # just written: what
                top.save_sessions(config, sessions)                                             # it reads
                passstates.review(config["state_dir"], record["repo"], record["pr"], record.get("head"), "running",
                                  passstates.APP, why="text only" if record.get(myprs.TEXT_ONLY) else "")
                return
