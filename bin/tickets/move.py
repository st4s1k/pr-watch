"""Jira moves, made by PR Watch's own code, never by a session or a prompt (the guard keeps Jira writes out of the
sessions). Each point of a ticket's work (movepoints.py) moves it to the Jira status Settings ›
Tickets › Jira moves maps it to (jiramoves.py): By itself, at the next check, or Ask me, a question on the ticket's row
that Move answers (answer()) and Not now drops. A move is the transition Jira offers whose target is that status, by its
name, else the shortest path of transitions that passes no done, Won't Do, Blocked, Closed or Reopened status but its
target (jirapath.py); none is no move, and the row's owner line says so: "Jira has no way from Pending to Ready to Test."
(its hover: "Jira offers Closed, Won't Do, Blocked from Pending."). A merge QA cannot test goes to Closed (qacall.py).
The start only
moves a ticket Jira has in To Do, and nothing leaves Jira's done category. What each point did is kept in
<state_dir>/tickets/moves.json, {"KEY:point": {key, point, status, state, said, why, at}}: "asked", "declined", "done" (it
moved, or was there) and "unreachable" are final; a failed Jira call is "failed", with its words on the row, in Errors, and is
tried again at the next check. A subtask of a story that is not yours never moves (family.foreign()). One line in
actions.log (Activity) per move, and one line in state-machine.log (table "jira", flowtables.JIRA): the point it
reached, or "asked" for a move asked of you."""
from __future__ import annotations

import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, jira, log, statemachine  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import failures, fields, flowtables, jirapath, jiramoves, movepoints, read, search, states  # noqa: E402
from tickets import qacall, sprintmove  # noqa: E402

FILE = "moves.json"
FAILED = "{key}: its move to {status} in Jira failed"   # in the Errors panel, followed by why
ASKED = "{words}. Move it to {status}?"      # the row's owner line: "You: its PR opened. Move it to Pending?"
KEPT = 86400                                           # s the words of a move stay on the row: a day
DONE = ("Moved", "Already")                            # the words of a move that is done
NOT_DONE = ("Move to",)                                # the words of a failed call: the row says them, muted
STUCK = "Jira has no way"                              # the owner line of a move Jira has no path for starts so
NO_WAY = STUCK + " from {at} to {status}."
OFFERS = "Jira offers {targets} from {at}."            # its hover, after a newline in the kept words
OFFERS_NONE = "Jira offers no move from {at}."


def issue(key: str) -> str:
    return f"/rest/api/3/issue/{key}"


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """{"KEY:point": its record} as kept, {} before the first."""
    return files.read_json(path(state_dir))


def _keep(state_dir: str, now: datetime, key: str, point: str, status: str, state: str, said: str, why: str,
          by: str = statemachine.CHECK) -> None:
    """The record of `key`'s `point`, and its line in the state log (not a failed move: it is tried again); once the
    ticket moved ("done"), the questions its other points still ask are taken back ("declined"): a Move on them
    would send it backwards."""
    with files.locked(path(state_dir)):
        data = kept(state_dir)
        if state == "done":
            for other in data.values():
                if other["key"] == key and other["state"] == "asked":
                    other.update(state="declined", said="")
        data[f"{key}:{point}"] = {"key": key, "point": point, "status": status, "state": state, "said": said,
                                  "why": why, "at": now.strftime(clock.STAMP)}
        files.write_json(path(state_dir), data)
    if state != "failed":
        statemachine.seen(state_dir, flowtables.JIRA, key, "asked" if state == "asked" else point, by,
                          why=f"{why}: {said or state}", at=data[f"{key}:{point}"]["at"], path=states.path(state_dir))


def transition(listed: list, status: str) -> dict | None:
    """The transition of Jira's list whose target is named `status`, its case ignored; None for none."""
    return next((one for one in listed if ((one.get("to") or {}).get("name") or "").strip().lower()
                 == status.strip().lower()), None)


def _lowered(why: str) -> str:
    return why[:1].lower() + why[1:]


def to_status(host: Host, site: str, state_dir: str, key: str, status: str, point: str, why: str = "") -> str:
    """Moves ticket `key` to `status`: what it did, in the row's words ("Moved to X", "Already in X", "Left in Y: not
    To Do" for a start of a ticket not in To Do, "Left in Y: done"; with no path, "Jira has no way from Y to X." and
    on a second line "Jira offers Z from Y." or "Jira offers no move from Y."). Takes the one transition to `status` when Jira offers it, else the
    shortest path jirapath.py finds. jira.Failed when a call failed."""
    ticket = host.jira.call(site, issue(key) + "?fields=status,issuetype,project").get("fields") or {}
    now = ticket.get("status") or {}
    name, category = now.get("name") or "its status", (now.get("statusCategory") or {}).get("key")
    if name.strip().lower() == status.strip().lower():
        return f"Already in {status}"
    if category == search.DONE:
        return f"Left in {name}: done"
    if point == "start" and category != search.TODO:
        return f"Left in {name}: not To Do"
    offered = host.jira.call(site, issue(key) + "/transitions").get("transitions") or []
    chosen = transition(offered, status)
    if chosen:
        host.jira.call(site, issue(key) + "/transitions", {"transition": {"id": chosen["id"]}})
        moved = (chosen.get("to") or {}).get("name") or status
        host.log(state_dir, f"{key}: moved to {moved} in Jira, {_lowered(why)}")
        return f"Moved to {moved}"
    project = (ticket.get("project") or {}).get("key") or key.rsplit("-", 1)[0]
    route = jirapath.shortest(host, site, project, (ticket.get("issuetype") or {}).get("name"), name, offered, status)
    if route:
        return _walk(host, site, state_dir, key, (name, offered), route, (status, why))
    targets = [name for name in ((one.get("to") or {}).get("name") for one in offered) if name]
    offers = OFFERS.format(targets=", ".join(targets), at=name) if targets else OFFERS_NONE.format(at=name)
    return NO_WAY.format(at=name, status=status) + "\n" + offers


def _walk(host: Host, site: str, state_dir: str, key: str, start: tuple, route: list, goal: tuple) -> str:
    """Makes the transitions of `route` (status names, the target last) from `start` = (its status, what Jira offers
    from there) toward `goal` = (the status asked for, why): each step after the first reads what Jira offers fresh,
    and a step it no longer offers is jira.Failed, tried again at the next check from where the ticket is. One line in
    actions.log per step."""
    at, offered = start
    status, why = goal
    for step in route:
        if offered is None:
            offered = host.jira.call(site, issue(key) + "/transitions").get("transitions") or []
        chosen = transition(offered, step)
        if not chosen:
            raise jira.Failed(None, f"Jira no longer offers a move from {at} to {step}")
        host.jira.call(site, issue(key) + "/transitions", {"transition": {"id": chosen["id"]}})
        at, offered = (chosen.get("to") or {}).get("name") or step, None
        host.log(state_dir, f"{key}: moved to {at} in Jira, "
                            + (f"on its way to {status}, " if step != route[-1] else "") + _lowered(why))
    return f"Moved to {at}"


def _final(said: str) -> str:
    return "done" if said.startswith(DONE) else "unreachable"


def follow(host: Host, state_dir: str) -> None:
    """After each check: each point reached (movepoints.found()) not handled yet moves its ticket (to_status()), or is
    asked on its row, as Settings says; a failed Jira call goes to the Errors panel and is tried again at the next
    check. A "merge" with no move is kept ("none"): the story's move counts it after the session's entry is gone."""
    config = dict(host.config(), state_dir=state_dir)
    wanted, site, data = jiramoves.rows(config), read.site_of(config), kept(state_dir)
    seen = {record["key"] for record in data.values() if record.get("point") == "merge"}
    reached = movepoints.found(state_dir, seen)
    _sprinted(host, config, state_dir, [key for key, point, _ in reached if point == "start"])
    _forget_failures(host, state_dir, data, {(key, point) for key, point, _ in reached}, wanted)
    for key, point, words in reached:
        status, how = wanted[point]
        before = (data.get(f"{key}:{point}") or {}).get("state")
        if before not in (None, "failed"):
            continue
        now = host.clock()
        try:
            closes = point in qacall.POINTS and qacall.cannot_test(host, site, state_dir, key)
        except jira.Failed as failure:
            _failed(host, state_dir, now, (key, point, words), status or qacall.CLOSED, failure)
            continue
        if closes:
            _move(host, site, state_dir, now, (key, point, words), qacall.CLOSED, qacall.SAID)
        elif status is None:
            if point == "merge":
                _keep(state_dir, now, key, point, "", "none", "", words)
        elif how == "ask":
            _keep(state_dir, now, key, point, status, "asked", ASKED.format(words=_lowered(words), status=status), words)
        else:
            _move(host, site, state_dir, now, (key, point, words), status)


def _sprinted(host: Host, config: dict, state_dir: str, started: list) -> None:
    """A started ticket still in a future sprint (its Start's move failed) is moved into the active one again."""
    rows = read.kept(state_dir).get("rows") or []
    for row in rows:
        if row["key"] in started and not search.done(row):
            sprintmove.attempt(host, config, state_dir, row, rows)


def _move(host: Host, site: str, state_dir: str, now: datetime, reached: tuple, status: str,
          done_said: str = "") -> None:
    """Moves the ticket of `reached` = (key, point, words) to `status` and keeps what it did; `done_said`: the row's
    words once it is there, instead of "Moved to <status>"."""
    key, point, words = reached
    try:
        said = to_status(host, site, state_dir, key, status, point, words)
    except jira.Failed as failure:
        _failed(host, state_dir, now, reached, status, failure)
        return
    failures.worked(host, state_dir, FAILED.format(key=key, status=status))
    state = _final(said)
    _keep(state_dir, now, key, point, status, state, done_said if done_said and state == "done" else said, words)


def _failed(host: Host, state_dir: str, now: datetime, reached: tuple, status: str, failure: jira.Failed) -> None:
    """A failed Jira call on the way to `status`: one record in Errors and the row's words; tried again at the next
    check."""
    key, point, words = reached
    failures.failed(host, state_dir, FAILED.format(key=key, status=status), failure)
    _keep(state_dir, now, key, point, status, "failed",
          f"Move to {status} failed: {log.one_line(failure, 200)}; tried again at the next check", words)


def _forget_failures(host: Host, state_dir: str, data: dict, reached: set, wanted: dict) -> None:
    """A failed move that is not tried again (its point is no longer reached, or its row names another status or no
    move) goes from the Errors panel and from the file. A merge's failed move to Closed is still tried (qacall.py)."""
    for slot, record in data.items():
        key, point = record["key"], record["point"]
        tried = {wanted[point][0], qacall.CLOSED} if point in qacall.POINTS else {wanted[point][0]}
        if record["state"] != "failed" or ((key, point) in reached and record["status"] in tried):
            continue
        failures.worked(host, state_dir, FAILED.format(key=key, status=record["status"]))
        with files.locked(path(state_dir)):
            now = kept(state_dir)
            now.pop(slot, None)
            files.write_json(path(state_dir), now)


def answer(host: Host, state_dir: str, key: str, point: str, yes: bool) -> tuple:
    """Move (`yes`) or Not now on the question of `key`'s row: (200, {"ok", "message" when not}). Move makes the move
    at once; a failed call answers not ok and the question stays."""
    record = kept(state_dir).get(f"{key}:{point}") or {}
    if record.get("state") != "asked":
        return 200, {"ok": False, "message": "There is nothing to move."}
    now, status = host.clock(), record["status"]
    if not yes:
        _keep(state_dir, now, key, point, status, "declined", "", record.get("why") or "", states.BY_YOU)
        return 200, {"ok": True}
    config = dict(host.config(), state_dir=state_dir)
    try:
        said = to_status(host, read.site_of(config), state_dir, key, status, point, record.get("why") or "")
    except jira.Failed as failure:
        return 200, {"ok": False, "message": f"Move to {status} failed: {log.one_line(failure, 200)}"}
    _keep(state_dir, now, key, point, status, _final(said), said, record.get("why") or "", states.BY_YOU)
    return 200, {"ok": True}


def said(state_dir: str, now: datetime) -> dict:
    """{key: {"text", "hover", "ask": {"point"} or None, "failed", "stuck"}}: what each ticket's row says of its Jira
    moves: the question it waits on (the newest), else the words of the newest move of the last day. "stuck" is a move
    Jira has no path for (its "hover" says what Jira offers); "failed" a call that failed."""
    found = {}
    for record in sorted(kept(state_dir).values(), key=lambda one: one.get("at") or ""):
        seen = clock.since(record.get("at"), now)
        asked = record.get("state") == "asked"
        if not asked and (not record.get("said") or record.get("state") == "declined" or seen is None or seen > KEPT):
            continue
        if asked or not (found.get(record["key"]) or {}).get("ask"):
            text, _, hover = record["said"].partition("\n")
            found[record["key"]] = {"text": text, "hover": hover, "ask": {"point": record["point"]} if asked else None,
                                    "failed": text.startswith(NOT_DONE), "stuck": text.startswith(STUCK)}
    return found
