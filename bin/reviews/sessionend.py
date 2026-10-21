"""A finished review's window: when it closes, what actions.log says then, and what its card says once it has.

A private review of your own PR (My PRs) whose card is clean ends its session by itself: its record, written by that
session, has no open finding (none found, or each one fixed, marked done, not relevant or fixed locally). A clean
pass ends at the turn after it finishes (the review timer's, every minute, or the watcher's), not stay_open_minutes
later; one with open findings stays open for questions as before and ends at the turn after its last finding is fixed
or marked, at once for a mark on its card (now()). It stays while someone has its window open (the dashboard's
terminal, tmux attach: it ends at the turn after they leave) and while a question of your session waits for its
answer; your session's last message to it counts as input (its time open for questions starts again), and one after
it has ended reopens it with its memory (bin/threadreview.py). A window that owes your session an answer (a question
on a finding open now: bin/reviewowes.py), its pass's or a reopened one, never closes for its time: only once it
answered, or Claude Code in it ended (then PR Watch reopens it); its card line and Sessions row then say "open until it
answers your session", never a time (closing()). Other people's PRs and short passes keep
their time open for questions: a pass ready for your approval may be asked why. A short pass of the PR waiting in
line (a failing-check pass: queue.json) closes an idle window early: not one someone has open, one that owes your
session an answer or one your session wrote to since its pass ended (held()). Every end of a finished pass's window
goes into actions.log with its why (close_why(), ended()); one with nothing to answer is kept in
<state_dir>/background/ended.json until its session is reopened, and its card says "session ended: nothing to
answer" (past()). The sessions' turn, your private review's record and what a review owes are the top's (top.py).
"""
from __future__ import annotations

import os
import sys
import traceback
from datetime import datetime, timedelta
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, tmux  # noqa: E402
from core.files import locked  # noqa: E402
from core.log import one_line  # noqa: E402
from reviews import jobwait, passcard, records  # noqa: E402
from reviews.top import Said, Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402
from thread import api as thread  # noqa: E402

Record = Dict[str, Any]

NOTHING = "nothing to answer"
WAITS = "waits (nothing asked)"                       # the end of a window an idle pass leaves to a short pass in line
OPEN, OWES, ASKED = "open", "owes", "asked"           # what holds a window from a short pass in line (held())
KEPT_DAYS = 28                                         # an ended session's note: its PR is long reviewed again by then


def nothing_open(top: Top, review: Optional[Record]) -> str:
    """Why a private review has nothing left to answer (no open finding), else "": "nothing open at abc1234",
    "all fixed at …", "every finding is marked …", "ready to push: …" (fixed locally)."""
    head = str((review or {}).get("head") or "")[:7]
    findings = [item for item in (review or {}).get("findings") or [] if isinstance(item, dict)]
    if not head or any(not item.get("mark") for item in findings):
        return ""
    local = [str(item.get("id")) for item in findings if top.fixed_locally(item)]
    if local:
        return (f"ready to push: {', '.join(local)} fixed locally against {head}, nothing left open; a push of exactly "
                "that change needs no new review")
    return (f"every finding is marked done or not relevant at {head}" if findings
            else f"all fixed at {head}" if (review or {}).get("fixed") else f"nothing open at {head}")


def nothing_left(top: Top, config: Dict[str, Any], record: Record) -> str:
    """Why a finished private review (its sessions.json record) has nothing left to answer (nothing_open()); "" while
    a finding is open, for a pass that recorded nothing (an early stop: the card shows an older review), and for any
    other pass."""
    if not record.get("private") or shortpasses.kind(record):
        return ""
    review = top.private_review(config, record.get("repo"), record.get("pr")) or {}
    try:
        its_own = clock.parse_stamp(review["reviewedAt"]) >= clock.parse_stamp(record["startedAt"])
    except (KeyError, TypeError, ValueError):
        return ""
    return nothing_open(top, review) if its_own else ""


def busy(config: Dict[str, Any], record: Record, name: Optional[str], server: str) -> bool:
    """True while its window is still wanted with nothing left to answer: someone has it open (a tmux client)."""
    clients = tmux.run("list-clients", "-t", f"={name}", "-F", "#{client_name}", server=server)
    return clients.returncode == 0 and bool(clients.stdout.strip())


def replied(config: Dict[str, Any], record: Record) -> Tuple[Optional[datetime], bool]:
    """(when your session last wrote to the review of this private pass's PR since the pass started, or None; True
    while a question of it since then waits for the review's answer) (bin/thread/): its window answers it."""
    if not record.get("private") or shortpasses.kind(record) or not record.get("repo"):
        return None, False
    entry = thread.of(config["state_dir"], record["repo"], record["pr"])
    since = [message for message in entry.get("log") or [] if message["at"] >= str(record.get("startedAt") or "")]
    asked = [message["at"] for message in since if message.get("to") == thread.REVIEW]   # this pass's, not older ones'
    return (clock.parse_stamp(max(asked)) if asked else None), bool(thread.waiting(dict(entry, log=since)))


def owes(top: Top, config: Dict[str, Any], record: Record) -> bool:
    """True while the private review in this window (its pass's or a reopened one) owes your session an answer
    (the top's owed()): its time open for questions does not end it."""
    return bool(record.get("private") and not shortpasses.kind(record) and record.get("repo")
                and top.owed(config, record["repo"], record["pr"]))


def over(stay: Any) -> str:
    return f"its {stay} min open for questions are over"


def open_until(record: Record, last: Optional[datetime]) -> datetime:
    """When a finished pass's window closes for its time open for questions: `stay` minutes from its pass's end, or
    from your session's last message to it (last: replied()'s, or None)."""
    ended = clock.parse_stamp(record["passEndedAt"])
    return max(ended, last or ended) + timedelta(minutes=int(record["stay"]))


def closing(top: Top, config: Dict[str, Any], record: Record, until: Optional[str]) -> Dict[str, Any]:
    """What a finished window's card line and Sessions row say of its end: {"closesAt": until}, or {"closesAt": None,
    "owes": True} while it owes your session an answer (owes()): it stays until it answers, so no time is said."""
    return {"closesAt": None, "owes": True} if owes(top, config, record) else {"closesAt": until}


def pass_closing(top: Top, config: Dict[str, Any], record: Record) -> Dict[str, Any]:
    """closing() of a finished pass's window (its sessions.json record), its time counted as close_why() counts it."""
    return closing(top, config, record, open_until(record, replied(config, record)[0]).strftime(clock.STAMP))


def waiting_short(config: Dict[str, Any]) -> Dict[str, List[Record]]:
    """{"api#12": [the queue entries of the short passes waiting for that PR]} (queue.json), read once per turn."""
    entries = records.load(records.home(config, "queue.json"), [])
    found: Dict[str, List[Record]] = {}
    for entry in entries:
        if isinstance(entry, dict) and shortpasses.kind(entry):
            found.setdefault(f"{entry.get('repo')}#{entry.get('pr')}", []).append(entry)
    return found


def behind(record: Record, waiting: Dict[str, List[Record]]) -> str:
    """The noun of the first short pass in line (waiting_short()) for this window's PR that is not the window's own
    kind ("failing-check pass"), else ""."""
    for entry in waiting.get(f"{record.get('repo')}#{record.get('pr')}", []):
        if shortpasses.kind(entry) != shortpasses.kind(record):
            return str(shortpasses.noun(entry))
    return ""


def window_of(sessions: Dict[str, Any], reopened: Dict[str, Any], entry: Record) -> Optional[Tuple[str, Record]]:
    """(tmux name, record) of the window of the entry's PR that another kind of pass has (its review's, a short pass
    of another kind, a reopened one), None when none: a short pass in line starts after that window closes."""
    for name, group in ((records.session_name(entry["repo"], entry["pr"]), sessions),
                        (records.reopened_name(entry["repo"], entry["pr"]), reopened)):
        found = group.get(name)
        if found is not None and shortpasses.kind(found) != shortpasses.kind(entry):
            return name, found if isinstance(found, dict) else {}
    return None


def held(top: Top, config: Dict[str, Any], record: Record, name: str, server: Optional[str]) -> str:
    """What keeps an idle window from closing for a short pass in line: OPEN (someone has it open), OWES (it owes your
    session an answer, or a question of it waits), ASKED (your session wrote to it since its pass ended), else ""."""
    if busy(config, record, name, server or tmux.SERVER):
        return OPEN
    last, waits = replied(config, record)
    since = record.get("passEndedAt")
    if owes(top, config, record) or waits:
        return OWES
    return ASKED if since and last and last > clock.parse_stamp(since) else ""


def window_wait(top: Top, config: Dict[str, Any], sessions: Dict[str, Any], entry: Record) -> Any:
    """The queue listing's windowOpen of a short pass's entry: None with no other pass's window on its PR; OPEN or OWES
    while that window is held (held()); True while it is idle (it closes at the next turn)."""
    reopened = records.load(records.home(config, "reopened.json"), {})
    found = window_of(sessions, reopened, entry)
    if found is None:
        return None
    name, record = found
    return held(top, config, record, name, tmux.server_of(name)) or True


def close_why(top: Top, config: Dict[str, Any], record: Record, name: Optional[str], server: Optional[str], up: bool,
              now: datetime, waiting: Optional[Dict[str, List[Record]]] = None) -> str:
    """Why a finished pass's window (tmux `name`, on `server`; up: its Claude Code runs) closes in this turn, said in
    actions.log; "" while it stays open: its time open for questions (open_until()), or a short pass waiting for its
    PR (`waiting`: waiting_short()) when it is idle (held())."""
    if not up:
        return "its Claude Code ended" if server else "its window was closed"
    left = nothing_left(top, config, record)
    last, waits = replied(config, record)
    if left and not waits and not busy(config, record, name, server or tmux.SERVER):   # up: on its own server
        return f"{NOTHING} ({left})"
    if (noun := behind(record, waiting or {})) and not held(top, config, record, name or "", server):
        return f"a {noun} {WAITS}"
    if now >= open_until(record, last) and not owes(top, config, record):
        return over(record["stay"])
    return ""


def reopened_why(top: Top, config: Dict[str, Any], record: Record, up: bool, stay: int, now: datetime,
                 waiting: Optional[Dict[str, List[Record]]] = None) -> str:
    """Why a reopened session's window (reopened.json's record; up: its Claude Code runs) closes in this turn, "" while
    it stays: `stay` minutes after its last input, never while it owes your session an answer (owes()); an idle one
    closes at once for a short pass waiting for its PR (`waiting`: waiting_short())."""
    if not up:
        return "its Claude Code ended"
    if noun := behind(record, waiting or {}):
        name = records.reopened_name(record["repo"], record["pr"])
        if not held(top, config, dict(record, passEndedAt=None), name, tmux.server_of(name)):   # copied from its pass
            return f"a {noun} {WAITS}"
    try:
        last = clock.parse_stamp(record.get("lastInput") or record["openedAt"])
    except (KeyError, TypeError, ValueError, AttributeError):
        last = None
    return "" if last and now < last + timedelta(minutes=stay) or owes(top, config, record) else over(stay)


def finished(tag: str, what: str, name: str, record: Record, why: str) -> str:
    """actions.log's line for a pass's end: its window stays open for questions, or (why) closes in the same turn."""
    return f"{tag}: {what} finished" + ("" if why else f"; tmux {name} stays open {record['stay']} min for questions")


def ended(top: Top, config: Dict[str, Any], name: str, record: Record, why: str, now: datetime, tag: str, what: str,
          recheck: Optional[str]) -> List[Said]:
    """A finished pass's window closed for `why` (close_why()): actions.log's lines (recheck: the note of a recheck
    that ran in it and was ended as a Stop ends one, None when none ran), and one with nothing to answer kept for its
    card."""
    said: List[Said] = [] if recheck is None else [
        (f"{tag}: background review closed while a recheck ran (tmux {name}){recheck}", None)]
    if why.startswith(NOTHING):
        keep(top, config, record, now)
    word = "window closed" if why.endswith(WAITS) else "session ended"
    return said + [(f"{tag}: {what} {word}: {why} (tmux {name})", None)]


def notes_path(config: Dict[str, Any]) -> str:
    return os.path.join(config["state_dir"], "background", "ended.json")


def notes(top: Top, config: Dict[str, Any]) -> Dict[str, Any]:
    """ended.json's notes, a broken one said in the Errors panel (the top's report())."""
    return files.read_own(notes_path(config), top.report, {}, dict, config["state_dir"])


def keep(top: Top, config: Dict[str, Any], record: Record, now: datetime) -> None:
    """Its window closed with nothing to answer: kept for its card (past()), notes older than KEPT_DAYS dropped."""
    path, since = notes_path(config), now - timedelta(days=KEPT_DAYS)
    with locked(path):
        kept = {key: note for key, note in notes(top, config).items() if isinstance(note, dict)
                and str(note.get("at") or "") >= since.strftime(clock.STAMP)}
        kept[f"{record['repo']}#{record['pr']}"] = {"session": record.get("session"), "at": now.strftime(clock.STAMP)}
        files.write_json(path, kept)


def forget(top: Top, config: Dict[str, Any], repo_name: str, number: Any) -> None:
    """Its session reopened (Open terminal, your session's message to it): the card no longer says it ended with
    nothing to answer."""
    path = notes_path(config)
    if not os.path.exists(path):
        return
    with locked(path):
        kept = notes(top, config)
        if kept.pop(f"{repo_name}#{int(number)}", None) is not None:
            files.write_json(path, kept)


def past(top: Top, config: Dict[str, Any], reopened: Any, repo_name: str, number: Any,
         sessions: Dict[str, Any]) -> Optional[Dict[str, Any]]:
    """A PR's latest review session once its window has closed (Open terminal reopens it): {at (its pass's end, or
    its start), startedAt, queuedAt (when its PR went in line, or None), head, session, open (reopened now), why
    (nothing to reopen: why, else None), ended ("session ended: nothing to answer" when it ended so, else None),
    reviewed (its finished steps and when it ran: passcard.reviewed())}; None while its pass's window is open, or
    when it never had a session."""
    if sessions["sessions"].get(f"{repo_name}#{number}"):
        return None
    record = records.latest(config, repo_name, number)
    if not record:
        return None
    note = notes(top, config).get(f"{repo_name}#{number}")
    ended = isinstance(note, dict) and bool(record.get("session")) and note.get("session") == record["session"]
    return {"at": record.get("passEndedAt") or record.get("startedAt"), "startedAt": record.get("startedAt"),
            "queuedAt": record.get("queuedAt"), "head": (record.get("head") or "")[:7] or None,
            "session": record.get("session"), "open": records.reopened_name(repo_name, number) in reopened,
            "why": top.reopenable(config, record) or None, "ended": f"session ended: {NOTHING}" if ended else None,
            "reviewed": passcard.reviewed(records.home(config, records.session_name(repo_name, number), "status"),
                                          record)}


def now(top: Top, config: Dict[str, Any], repo_name: str, number: int) -> List[Said]:
    """A finding marked on its card (dashboard/mine.py): the PR's finished private review that has nothing left to
    answer ends now, not at the timer's next turn. Returns what it said. Never raises: the mark is saved, and the
    timer's turn ends it within a minute."""
    path, name = records.home(config, "sessions.json"), records.session_name(repo_name, number)
    record = records.load(path, {}).get(name)
    if not isinstance(record, dict) or not record.get("passEndedAt") or not nothing_left(top, config, record):
        return []                                         # the usual answer, without the sessions' lock
    try:
        with locked(path):
            sessions = records.load(path, {})
            said = top.settle_one(config, sessions, name, clock.clock()) if name in sessions else []
            top.save_sessions(config, sessions)
        top.tell(config, said)
        if said:
            jobwait.ended(top, config)                    # its window was a job: an update that waited tries now
        return said
    except Exception as failure:
        top.report(top.SOURCE, "warning", f"{repo_name} #{number}: the review's session did not end after its last "
                   f"finding was marked: {one_line(failure, 200)}", detail=traceback.format_exc(),
                   fix_hint="Nothing to do: the review timer ends it within a minute.", state_dir=config["state_dir"])
        return []
