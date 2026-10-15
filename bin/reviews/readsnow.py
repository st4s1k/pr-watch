"""What the review of a PR that runs now reads, so the queue never shows or starts a second pass for the same head
(bin/background.py: shown(), queue(), drop_hidden(), slots()): a private pass (the head and the title-and-description
hash its self-start read: background.begun()), else the review answering your session while it reads a push
(bin/threadread.py: its own start file, while the session that started it runs in its window and within a pass's time
limit), else the live claim of someone else's PR (start-pass's, or a pass by hand). Your private review's record,
the claims and a pass's time limit are the top's (top.py)."""
from __future__ import annotations

import sys
from datetime import datetime, timedelta
from typing import Any, Dict, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, tmux  # noqa: E402
from reviews import records  # noqa: E402
from reviews.top import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402
from thread import api as thread  # noqa: E402

Reads = Tuple[Optional[str], Optional[str]]            # (head, title-and-description hash), each None when unknown

THREAD = "talk"                                        # the review answering your session: its own start and findings
                                                       # files, <pr>.talk.*: named before threads, kept (bin/thread/)


def sessions_of(config: Dict[str, Any]) -> Dict[str, Any]:
    """The background sessions' records (sessions.json)."""
    return records.load(records.home(config, "sessions.json"), {})


def private_pass(sessions: Dict[str, Any], repo_name: Optional[str], number: Any) -> Optional[Dict[str, Any]]:
    """The record of the private pass of this PR that runs now (not its window left open for questions, not a short
    pass), or None."""
    return next((record for record in sessions.values()
                 if isinstance(record, dict) and record.get("private") and not record.get("passEndedAt")
                 and not shortpasses.kind(record)
                 and record.get("repo") == repo_name and str(record.get("pr")) == str(number)), None)


def reads_now(top: Top, config: Dict[str, Any], repo_name: Optional[str], number: Any,
              sessions: Optional[Dict[str, Any]] = None, claims: Optional[Dict[Tuple[Any, int], Any]] = None,
              in_thread: bool = True) -> Reads:
    """(head, text): what the review of this PR that runs now reads, (None, None) when none runs or it has not read the
    PR yet. A private review: the head and the title-and-description hash its self-start read; else (in_thread) the
    review answering your session reading a push (thread_reads()); someone else's PR: the head of its live claim, text
    None."""
    sessions = sessions_of(config) if sessions is None else sessions
    running = private_pass(sessions, repo_name, number)
    if running is not None:
        return running.get("head"), running.get("text")
    reading = thread_reads(top, config, repo_name, number) if in_thread else (None, None)
    if reading[0]:
        return reading
    claims = top.live_claims(config) if claims is None else claims
    claim = claims.get((repo_name, int(number))) if str(number).isdigit() else None
    return (claim or {}).get("head"), None


def of_pass(top: Top, config: Dict[str, Any], record: Dict[str, Any]) -> Reads:
    """(head, text) the pass of this session record reads, read before its end (a Stop, its time limit, its death):
    what drop_hidden() takes off with it; never the reading of the review answering your session."""
    return reads_now(top, config, record.get("repo"), record.get("pr"), {"pass": record}, in_thread=False)


def already_read(running: Reads, head: Optional[str], text: Optional[str] = None) -> bool:
    """True when the review that runs now (reads_now()) reads `head` (whole, or its first 7) and, for a private review,
    the same title and description (`text`): a queue entry for them would only be dropped at its start."""
    have, read = running
    return bool(have and head and len(head) >= 7 and have.startswith(head) and (not text or read == text))


def entry_reads(top: Top, config: Dict[str, Any], entry: Dict[str, Any]) -> Reads:
    """(head, text) a queue entry is for: its own (kept since this rule), else for a private review from before it the
    newest the watcher put in line (the record's pushSeen and textSeen, or the head first seen); else (None, None)."""
    if entry.get("head"):
        return entry["head"], entry.get("text")
    if not entry.get("private"):
        return None, None
    record = top.private_review(config, entry.get("repo"), entry.get("pr")) or {}
    if record.get("head"):
        return record.get("pushSeen") or record["head"], record.get("textSeen")
    return records.load(top.seen_path(config, entry.get("repo"), entry.get("pr")), {}).get("head"), None


def thread_reads(top: Top, config: Dict[str, Any], repo_name: Optional[str], number: Any,
                 now: Optional[datetime] = None) -> Reads:
    """(head, text) the review answering your session reads now: its start file (bin/threadread.py), while the session
    that started it still runs in its window, for a pass's time limit (auto_review.session_minutes) at most; else
    (None, None)."""
    begun = records.load(top.start_path(config, repo_name, number, THREAD), {})
    try:
        at = clock.parse_stamp(begun["at"])
    except (KeyError, TypeError, ValueError):
        return None, None
    limit = timedelta(minutes=top.minutes(config, "session_minutes"))
    window = begun.get("tmux") or ""
    if not window or not begun.get("session") or records.session_at(config, window) != begun["session"] \
            or not tmux.alive(window) or (now or clock.clock()) >= at + limit:
        return None, None
    return begun.get("head"), begun.get("text")


def thread_busy(top: Top, config: Dict[str, Any]) -> Set[str]:
    """{"web#77", ...}: the PRs whose review answering your session reads a push now: no private review of them starts
    meanwhile."""
    return {key for key, (repo_name, number) in ((key, thread.pr_of(key)) for key in thread.read(config["state_dir"]))
            if repo_name and thread_reads(top, config, repo_name, number)[0]}
