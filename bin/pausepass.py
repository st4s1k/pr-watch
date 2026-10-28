#!/usr/bin/env python3
"""A running review paused, and going on later in its own session. The maintainer: "moving an item higher in the
review queue should pause the currently running worker and start a new worker for the higher item", then "now that we
can do it, I think a button somewhere in the queue on the job should be there, for pause".

Usage:
    pausepass.py pause <repo> <pr>      Pause on a running pass (the terminal's; the dashboard's Review queue row)
    pausepass.py resume <repo> <pr>     Resume on a paused one: first in its queue, at once with a free worker

- pause(): Pause on a running row of the Review queue (the panel's too), or the busy question's first answer
  (bin/busyfront.py). pr-watch presses Esc in the session's window, as you would, and keeps the window and the
  session; never during its own start or end step (in_step(): pr-watch's watch-prs.py running that step for the
  session), nor while it may wait at a question (Esc would answer it): the pause waits for the step ("pausing") and
  the next turn lands it (turn(): the watcher's tick, the time keeper's minute, which then runs the start step).
- A paused pass frees its worker (background.slots() counts it no more), so the next one starts: the PR it was paused
  for, or with Pause on its row what waits first in its queue ("madeWayFor", next_up()). It still holds its PR (no
  second pass of it) and its folder. On others' PRs its "reviewing" lock stays, line 2 of its status file saying why
  (the lock's "Waiting for:": "paused: another review went first", or "paused: its worker was freed by hand"), so
  nothing merges half-reviewed; each turn touches that file, so the status loop never takes it for a session gone
  quiet.
- go_on_next(): it goes on first in its queue, in its own session (the door types or sends "continue":
  reviews.tell), its work kept, once its turn came (due()): what it made way for has started (or needed no review any more), a worker
  of its queue came free after its pause (startsoon.freed(): a pass ends, its time limit, a Stop), or you pressed
  Resume. Never in the worker its own pause freed; a PR you sent to the front after its pause goes first (yields()). Paused by hand with nothing waiting, its worker stays free: it
  goes on at Resume or after the next review of its queue ends. Paused time does not count toward its time limit.
Only a press pauses, or the network drop (bin/netpasses.py); an event never does. Its state is the pass's record in
background/sessions.json: "pausing" ({at, by, for}), "paused" (since), "pausedBy", "madeWayFor" (what took its
worker), "resume" (Resume pressed), "pausedFor" (seconds paused in all, but what was not counted anyway: the Mac
asleep, the network pause), "uncountedAt", "statusLine" (its status file's line 2 before the pause).
"""
import os
import re
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import paneinput  # noqa: E402
from core.files import locked  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
queue_of = _reviewqueues.queue_of
import shortpass  # noqa: E402
import startsoon  # noqa: E402
from netpause import api as netpause  # noqa: E402

STEPS = ("start-pass", "end-pass", "release", "self-start", "self-end")   # pr-watch's own steps: never cut short
STEP_LINE = r"watch-prs\.py['\"]?\s+(?:" + "|".join(STEPS) + r")\s+\S+\s+\d+\s+"   # "watch-prs.py end-pass api 215 <session>"
FOR_ANOTHER = "paused: another review went first"     # its status line 2, the lock's "Waiting for:"
BY_HAND = "paused: its worker was freed by hand"
PAUSED = " paused from "                               # in the line a pause that lands says (landed())
GO_ON = "continue"                                     # what pr-watch tells a paused session to go on


def bg():
    import background                                     # here, not at the top: background imports this module
    return background


def held(record):
    """True for a pass that is paused, or waits for its own step to be (pausing)."""
    return isinstance(record, dict) and not record.get("passEndedAt") and bool(record.get("paused")
                                                                                or record.get("pausing"))


def paused(record):
    return isinstance(record, dict) and not record.get("passEndedAt") and bool(record.get("paused"))


def pausable(record):
    """True for a pass Pause may take: one that runs, not paused or pausing, not a short pass, not one that may wait
    at a question (asking: Esc would answer it, and Claude Code would end)."""
    return isinstance(record, dict) and not record.get("passEndedAt") and not held(record) \
        and not shortpass.kind(record) and not record.get("asking")


def key_of(record):
    return f"{record.get('repo')}#{record.get('pr')}"


def after(record, minutes, config):
    """`minutes` after the pass's start, the time it spent paused (pausedFor) not counted, nor the time the Mac slept or
    PR Watch waited for the network (netpause.uncounted)."""
    uncounted = netpause.uncounted(record, config["state_dir"])
    return prwatch.parse_stamp(record["startedAt"]) + timedelta(
        minutes=minutes, seconds=int(record.get("pausedFor") or 0) + int(uncounted))


def ends_at(record, config):
    """When a pass meets its time limit (after() its limit); None while paused: its limit does not count then."""
    return None if paused(record) else after(record, int(record["limit"]), config)


def ends_stamp(record, config):
    end = ends_at(record, config)
    return end.strftime(prwatch.STAMP) if end else None


def listed(record):
    """What the page shows of a pause (background.listing()): {"paused": since, "pausedBy", "resume": True after
    Resume}, {"pausing": True} while it waits for its step, else {}."""
    if paused(record):
        return {"paused": record["paused"], "pausedBy": record.get("pausedBy"),
                **({"resume": True} if record.get("resume") else {})}
    return {"pausing": True} if held(record) else {}


def in_step(session):
    """True while one of pr-watch's own start or end steps of `session` runs: a process (the step, or the shell that
    runs it) whose command line is "watch-prs.py <step> <repo> <pr> <session>". Never Claude Code's own line, nor
    the tmux one that started it: their prompt names the same steps, after "--session-id". A process list that cannot
    be read: False (the pause lands)."""
    step = re.compile(STEP_LINE + re.escape(session))
    return any(step.search(line) and "--session-id" not in line
               for line in prwatch.outside(["ps", "-axo", "args="], timeout=30).stdout.splitlines())


def status_path(config, name):
    return bg().home(config, name, "status")


def status_line(config, name, record, why):
    """Line 2 of the pass's status file (review-status.py: the lock's "Waiting for:"): `why`, or (why None) what it was
    before the pause. A pass with no status file yet (before its start step) is left so."""
    path = status_path(config, name)
    try:
        with open(path) as source:
            lines = source.read().splitlines()
    except OSError:
        return
    if why:
        record["statusLine"] = lines[1] if len(lines) > 1 else ""
    kept = why or record.pop("statusLine", "")
    prwatch.write_text(path, "\n".join([lines[0] if lines else ""] + ([kept] if kept else [])) + "\n")


def next_up(config, queue, name):
    """What takes the worker a pause by hand frees: another paused pass of `queue` whose turn came, else the PR of that
    queue the next free worker starts ("web#78"); None when nothing waits."""
    waiting = [key_of(record) for other, record in due(config) if queue_of(record) == queue and other != name]
    if waiting:
        return waiting[0]
    found = bg().listing(config)["queue"]
    return next((key for key, entry in found.items() if entry.get("place") == 1 and queue_of(entry) == queue), None)


def land(config, name, record, now):
    """The pause asked for (record["pausing"]) made now, unless the pass runs its own step or tmux takes no Esc: Esc
    in its window, its status line says why, its worker is free. Returns what to log ([] while it waits)."""
    asked = record.get("pausing")
    if not asked or in_step(record["session"]) or not paneinput.key(name, "Escape"):
        return []
    background = bg()
    record.pop("pausing")
    made_way = asked.get("for") or next_up(config, queue_of(record), name)
    set_paused(config, name, record, now, asked.get("by"), FOR_ANOTHER if asked.get("for") else BY_HAND,
               **({"madeWayFor": made_way} if made_way else {}))
    first = f"; {asked['for'].replace('#', ' #')} goes first" if asked.get("for") else ""
    return [(f"{record['repo']} PR {record['pr']}: {background.noun(record)}{PAUSED}{asked.get('by')} "
             f"(tmux {name}){first}", None)]


def set_paused(config, name, record, now, by, why, **more):
    """The pass paused at `now`, by `by`: its worker is free, line 2 of its status file says `why`. uncountedAt: the
    time not counted toward its limit so far (go_on_next() leaves out of its pause what was not counted anyway)."""
    record.update(paused=bg().stamp(now), pausedBy=by, uncountedAt=netpause.uncounted(record, config["state_dir"]),
                  **more)
    status_line(config, name, record, why)


def landed(said):
    """True when what a turn said holds a pause that landed: its worker is free, the start step may fill it."""
    return any(PAUSED in line for line, _ in said)


def turn(config, name, record, now):
    """background.settle_one()'s step for a pass that runs: a pause that waited for its step lands; a paused pass
    keeps its lock (its status file touched). Returns what to log for a paused pass, None for one that runs (its
    time limit and the rest as usual). One neither paused nor pausing: the network pause's step (bin/netpasses.py)."""
    if not held(record):
        import netpasses                                  # here: it imports this module
        return netpasses.turn(config, name, record, now)
    said = land(config, name, record, now) if not paused(record) else []
    if not paused(record):
        return None
    import netpasses                                      # here: it imports this module
    netpasses.wake(config, record, now)                   # one the network drop paused: on again after its end
    try:
        os.utime(status_path(config, name))
    except OSError:                                    # no status file yet: no lock, nothing to keep
        pass
    return said


def pause(config, repo_name, number, by="the dashboard", first=None):
    """Pause on the pass of one PR, from `by`; first: the PR it makes way for ("web#78", the busy question's answer).
    Returns (ok, message, landed): landed False while the pause waits for the pass's own step."""
    background, short = bg(), f"{repo_name} #{number}"
    name, path = background.session_name(repo_name, number), background.home(config, "sessions.json")
    with locked(path):
        sessions = background.load(path, {})
        record = sessions.get(name)
        if held(record):
            return True, f"{short} is paused already" if paused(record) else f"{short} pauses once its step ends", \
                False
        if not pausable(record):
            return False, (f"{short} may be waiting at a question: answer it in its window first" if (record or {}).get(
                "asking") and not record.get("passEndedAt") else f"{short}: no review of it runs"), False
        record["pausing"] = dict({"at": background.stamp(prwatch.clock()), "by": by}, **({"for": first} if first else {}))
        said = land(config, name, record, prwatch.clock())
        background.save_sessions(config, sessions)
    background.tell(config, said)
    then = f"; {first.replace('#', ' #')} starts in its worker" if first else "; its worker takes the next"
    if said:
        return True, f"{short} paused: it goes on next, in its own session{then}", True
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {background.noun(record)} pauses after its "
                                            f"start or end step (asked from {by})")
    return True, f"{short} pauses once its start or end step ends{then}", False


def resume(config, repo_name, number, by="the dashboard"):
    """Resume (Go first on a paused card): the paused pass first in its queue, going on at once with a free worker
    (start: the caller runs the start step), else at the next free one. On a pass still waiting for its step, the
    pause is called off. Returns (ok, message, start)."""
    background, short = bg(), f"{repo_name} #{number}"
    name, path = background.session_name(repo_name, number), background.home(config, "sessions.json")
    with locked(path):
        sessions = background.load(path, {})
        record = sessions.get(name)
        if held(record) and not paused(record):
            record.pop("pausing")
            background.save_sessions(config, sessions)
            return True, f"{short}: its pause is called off, it goes on", False
        if not paused(record):
            return False, f"{short}: not paused", False
        record["resume"] = background.stamp(prwatch.clock())   # when: a PR you send to the front later goes first
        background.save_sessions(config, sessions)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {background.noun(record)} to go on first, "
                                            f"from {by}")
    if startsoon.free(config, queue_of(record)):
        return True, f"{short} goes on now, in its own session", True
    return True, f"{short} goes on first, when a worker is free", False


def due(config, sessions=None):
    """The paused passes whose turn came, the one paused first first: Resume pressed, a worker of its queue came free
    after its pause (startsoon.freed()), or what it made way for has taken that worker (started, gone on) or left the
    queue without it (it needed no review any more). [(name, record)]."""
    background = bg()
    sessions = background.load(background.home(config, "sessions.json"), {}) if sessions is None else sessions
    waiting = {key_of(entry) for entry in background.load(background.home(config, "queue.json"), [])
               if isinstance(entry, dict)} | {key_of(record) for record in sessions.values() if paused(record)}

    def turn_came(record):
        freed = prwatch.mark_of(background.home(config), f"{startsoon.FREED}.{queue_of(record)}") or ""
        return record.get("resume") or freed > record["paused"] \
            or record.get("madeWayFor") and record["madeWayFor"] not in waiting
    return sorted(((name, record) for name, record in sessions.items() if paused(record) and turn_came(record)),
                  key=lambda pair: pair[1]["paused"])


def yields(found, record):
    """True when a PR of the paused pass's queue that may start was sent to the front (Go first, Review now, the busy
    question's answer) after its pause or its Resume: what you pressed last goes first. found: background.listing()'s
    queue."""
    since = record["resume"] if isinstance(record.get("resume"), str) else record["paused"]
    return any(entry.get("place") and entry.get("asked") and queue_of(entry) == queue_of(record)
               and (entry.get("at") or "") > since for entry in found.values())


def go_on_next(config, full, now):
    """background.start_next()'s first step: the first paused pass whose turn came (due()) goes on, in a queue with a
    free worker (not in `full`), unless a PR sent to the front after it goes first (yields()): pr-watch tells
    "continue" to its session. Returns what to log; [] when none."""
    background = bg()
    path = background.home(config, "sessions.json")
    with locked(path):
        sessions = background.load(path, {})
        found = None
        for name, record in due(config, sessions):
            found = background.listing(config)["queue"] if found is None else found
            if queue_of(record) not in full and not yields(found, record):
                break
        else:
            return []
        mark = f"(go on after the pause of {record['paused']})"      # the same pause is never told twice
        spent = (now - prwatch.parse_stamp(record["paused"])).total_seconds() \
            - (netpause.uncounted(record, config["state_dir"]) - float(record.get("uncountedAt") or 0))   # asleep
        record["pausedFor"] = int(record.get("pausedFor") or 0) + max(0, int(spent))   # or no network: not twice
        for key in ("paused", "pausedBy", "madeWayFor", "resume", "uncountedAt"):
            record.pop(key, None)
        status_line(config, name, record, None)
        background.save_sessions(config, sessions)
    # It typed from the start (b9b20c1aa, 2026-10-07), before the messenger came (f0e5181b8, 2026-10-08): the door
    # still types for a pass with no socket.
    status, notice = reviews.tell(config, {
        "name": name, "session": record.get("session"), "where": record.get("where"), "tmux": name,
        "key": f"{record['repo']} PR {record['pr']}", "what": f'"{GO_ON}" after its pause'}, GO_ON, mark)
    return [(f"{record['repo']} PR {record['pr']}: {background.noun(record)} goes on after its pause (tmux {name})"
             + ("" if status in reviews.TOLD else f"; \"{GO_ON}\" {status}: {notice}"), None)]


def victim(config, queue):
    """The pass of `queue` the busy question's Pause names: the one that started by itself last; when you asked for
    every one that runs (Review now, Go first), the one you asked for first. (name, record), or None."""
    background = bg()
    runs = [(name, record) for name, record in background.load(background.home(config, "sessions.json"), {}).items()
            if pausable(record) and queue_of(record) == queue]
    own = [pair for pair in runs if not pair[1].get("asked")]
    if own:
        return max(own, key=lambda pair: pair[1].get("startedAt") or "")
    return min(runs, key=lambda pair: pair[1].get("queuedAt") or pair[1].get("startedAt") or "", default=None)


def freed(config, record, by=None):
    """startsoon.freed() for a pass that ended or was stopped, but not a paused one: it held no worker."""
    if not paused(record):
        startsoon.freed(config, by, queue_of(record))


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] not in ("pause", "resume") or not args[2].isdigit():
        sys.exit(__doc__)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[1])
    ok, message, start = (pause if args[0] == "pause" else resume)(config, repo["name"], int(args[2]), "the terminal")
    print(message, file=sys.stdout if ok else sys.stderr)
    if start:
        bg().start_now(config)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
