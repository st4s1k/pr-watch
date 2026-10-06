#!/usr/bin/python3
"""A finished review's window: when it closes, what actions.log says then, and what its card says once it has.

A private review of your own PR (My PRs) whose card is clean ends its session by itself: its record, written by that
session, has no open finding (none found, or each one fixed, marked done, not relevant or fixed locally). A clean
pass ends at the turn after it finishes (the review timer's, every minute, or the watcher's), not stay_open_minutes
later; one with open findings stays open for questions as before and ends at the turn after its last finding is fixed
or marked, at once for a mark on its card (now()). It stays while someone has its window open (the dashboard's
terminal, tmux attach: it ends at the turn after they leave) and while its PR's channel is open (the review answers
there, or is about to join: it ends with the channel, bin/channeljoin.py). Other people's PRs and conflict passes keep
their time open for questions: a pass ready for your approval may be asked why. Every end of a finished pass's window
goes into actions.log with its why (close_why(), ended()); one with nothing to answer is kept in
<state_dir>/background/ended.json until its session is reopened, and its card says "session ended: nothing to
answer" (past()).
"""
import os
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import channeltalk  # noqa: E402
import passcard  # noqa: E402
from filelock import locked  # noqa: E402
import jobwait  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402

NOTHING = "nothing to answer"
KEPT_DAYS = 28                                         # an ended session's note: its PR is long reviewed again by then


def nothing_left(config, record):
    """Why a finished private review (its sessions.json record) has nothing left to answer, in the channel's words
    (channeltalk.nothing_left(): "nothing open at abc1234", "all fixed at …", "every finding is marked …"); "" while
    a finding is open, for a pass that recorded nothing (an early stop: the card shows an older review), and for any
    other pass."""
    if not record.get("private") or record.get("conflict"):
        return ""
    review = selfreview.read(config, record.get("repo"), record.get("pr")) or {}
    try:
        its_own = prwatch.parse_stamp(review["reviewedAt"]) >= prwatch.parse_stamp(record["startedAt"])
    except (KeyError, TypeError, ValueError):
        return ""
    return channeltalk.nothing_left(review) if its_own else ""


def busy(config, record, name, server, tmux):
    """True while its window is still wanted with nothing left to answer: someone has it open (a tmux client), or
    its PR's channel is open (it answers there, or is about to join)."""
    talk = channel.opened(config, record["repo"], record["pr"]) or {}
    if talk and not talk.get("closed"):
        return True
    clients = tmux("list-clients", "-t", f"={name}", "-F", "#{client_name}", server=server)
    return clients.returncode == 0 and bool(clients.stdout.strip())


def close_why(config, record, name, server, up, now, tmux):
    """Why a finished pass's window (tmux `name`, on `server`; up: its Claude Code runs) closes in this turn, said in
    actions.log; "" while it stays open. An open channel that has it as its other side keeps it. tmux: background's
    one way to tmux."""
    if not up:
        return "its Claude Code ended" if server else "its window was closed"
    if channel.holds(config, name, record.get("session")):
        return ""
    left = nothing_left(config, record)
    if left and not busy(config, record, name, server, tmux):
        return f"{NOTHING} ({left})"
    if now >= prwatch.parse_stamp(record["passEndedAt"]) + timedelta(minutes=int(record["stay"])):
        return f"its {record['stay']} min open for questions are over"
    return ""


def finished(tag, what, name, record, why):
    """actions.log's line for a pass's end: its window stays open for questions, or (why) closes in the same turn."""
    return f"{tag}: {what} finished" + ("" if why else f"; tmux {name} stays open {record['stay']} min for questions")


def ended(config, name, record, why, now, tag, what, recheck):
    """A finished pass's window closed for `why` (close_why()): actions.log's lines (recheck: the note of a recheck
    that ran in it and was ended as a Stop ends one, None when none ran), and one with nothing to answer kept for its
    card."""
    said = [] if recheck is None else [
        (f"{tag}: background review closed while a recheck ran (tmux {name}){recheck}", None)]
    if why.startswith(NOTHING):
        keep(config, record, now)
    return said + [(f"{tag}: {what} session ended: {why} (tmux {name})", None)]


def notes_path(config):
    return os.path.join(config["state_dir"], "background", "ended.json")


def keep(config, record, now):
    """Its window closed with nothing to answer: kept for its card (past()), notes older than KEPT_DAYS dropped."""
    path, since = notes_path(config), now - timedelta(days=KEPT_DAYS)
    with locked(path):
        notes = prwatch.read_state(path, state_dir=config["state_dir"])
        notes = {key: note for key, note in notes.items() if isinstance(note, dict)
                 and str(note.get("at") or "") >= since.strftime(prwatch.STAMP)}
        notes[f"{record['repo']}#{record['pr']}"] = {"session": record.get("session"),
                                                     "at": now.strftime(prwatch.STAMP)}
        prwatch.write_json(path, notes)


def forget(config, repo_name, number):
    """Its session reopened (Open terminal, a channel's join): the card no longer says it ended with nothing to
    answer."""
    path = notes_path(config)
    if not os.path.exists(path):
        return
    with locked(path):
        notes = prwatch.read_state(path, state_dir=config["state_dir"])
        if notes.pop(f"{repo_name}#{int(number)}", None) is not None:
            prwatch.write_json(path, notes)


def past(config, reopened, repo_name, number, sessions):
    """A PR's latest review session once its window has closed (Open terminal reopens it): {at (its pass's end, or
    its start), head, session, open (reopened now), why (nothing to reopen: why, else None), ended ("session ended:
    nothing to answer" when it ended so, else None), reviewed (its finished steps: passcard.reviewed())}; None while its
    pass's window is open, or when it never had a session."""
    import background                                     # here, not at the top: background imports this module
    if sessions["sessions"].get(f"{repo_name}#{number}"):
        return None
    record = background.latest(config, repo_name, number)
    if not record:
        return None
    note = prwatch.read_state(notes_path(config), state_dir=config["state_dir"]).get(f"{repo_name}#{number}")
    ended = isinstance(note, dict) and bool(record.get("session")) and note.get("session") == record["session"]
    return {"at": record.get("passEndedAt") or record.get("startedAt"), "head": (record.get("head") or "")[:7] or None,
            "session": record.get("session"), "open": background.reopened_name(repo_name, number) in reopened,
            "why": background.reopenable(config, record) or None, "ended": f"session ended: {NOTHING}" if ended else None,
            "reviewed": passcard.reviewed(background.home(config, background.session_name(repo_name, number),
                                                          "status"))}


def now(config, repo_name, number):
    """A finding marked on its card (dashboard/mine.py): the PR's finished private review that has nothing left to
    answer ends now, not at the timer's next turn. Returns what it said. Never raises: the mark is saved, and the
    timer's turn ends it within a minute."""
    import background                                     # here, not at the top: background imports this module
    path, name = background.home(config, "sessions.json"), background.session_name(repo_name, number)
    record = background.load(path, {}).get(name)
    if not isinstance(record, dict) or not record.get("passEndedAt") or not nothing_left(config, record):
        return []                                         # the usual answer, without the sessions' lock
    try:
        with locked(path):
            sessions = background.load(path, {})
            said = background.settle_one(config, sessions, name, prwatch.clock()) if name in sessions else []
            background.save_sessions(config, sessions)
        background.tell(config, said)
        if said:
            jobwait.ended(config)                         # its window was a job: an update that waited tries now
        return said
    except Exception as failure:
        prwatch.report(background.SOURCE, "warning", f"{repo_name} #{number}: the review's session did not end after "
                       f"its last finding was marked: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       fix_hint="Nothing to do: the review timer ends it within a minute.",
                       state_dir=config["state_dir"])
        return []
