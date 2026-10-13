#!/usr/bin/env python3
"""The review passes and the network pause (bin/netpause/). A pass the drop cut off (the end of its screen holds Claude
Code's own "API Error" line for a connection that failed) is paused as Pause pauses one (bin/pausepass.py), by "the
network drop": its worker is free, its session and folder kept, and on others' PRs its "reviewing" lock stays, line
2 of its status file saying "paused: no network", so nothing merges half-reviewed. Once the pause ends, its turn comes:
it goes on first in its queue, in its own session (pausepass.go_on_next() types "continue", after the sessions' lock).
A pass Claude Code gives up on in the first minutes after the pause ended goes on the same way, once per pause. Its
time limit does not count the pause (netpause.uncounted()).

turn(): pausepass.turn()'s step for a pass that runs; wake(): its step for a paused one; go_on(): the pause's end."""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core.files import locked  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
from netpause import api as netpause  # noqa: E402

BY = "the network drop"                                # who paused it (pausedBy)
NO_NETWORK = "paused: no network"                      # its status line 2, the lock's "Waiting for:"
AFTER = timedelta(minutes=5)                           # after the pause ended, Claude Code may still give up


def turn(config, name, record, now):
    """A running pass: None as usual; else what to log, when the drop cut it off (paused now, and its turn come at once
    when the pause already ended)."""
    state_dir = config["state_dir"]
    ended = netpause.ended(state_dir)
    late = bool(ended) and record.get("netResumed") != ended and record["startedAt"] < ended \
        and now - prwatch.parse_stamp(ended) < AFTER
    if not (netpause.on(state_dir) or late) or not netpause.cut_off(screen(name)):
        return None
    pausepass.set_paused(config, name, record, now, BY, NO_NETWORK)
    wake(config, record, now)
    return [(f"{record['repo']} PR {record['pr']}: {pausepass.bg().noun(record)}{pausepass.PAUSED}{BY} (tmux {name}); "
             "it goes on in its session once GitHub and Claude answer", None)]


def wake(config, record, now):
    """A pass the drop paused: once the pause ended its turn comes (as Resume marks it), once per pause."""
    ended = netpause.ended(config["state_dir"])
    if record.get("pausedBy") == BY and ended and not record.get("resume"):
        record.update(resume=pausepass.bg().stamp(now), netResumed=ended)


def go_on(config, now):
    """The pause just ended (bin/pausedstart.py): each pass it paused goes on now, in its own session, as the start
    step makes them go on (go_on_next(), outside the sessions' lock), also in Manual or after hours, when no check
    comes to run that step. Nothing new starts here. Says what it did, and returns it."""
    background, said = pausepass.bg(), []
    path = background.home(config, "sessions.json")
    with locked(path):
        sessions = background.load(path, {})
        waiting = [record for record in sessions.values() if pausepass.paused(record) and record.get("pausedBy") == BY]
        for record in waiting:
            wake(config, record, now)
        if waiting:
            background.save_sessions(config, sessions)
    while waiting:
        busy = background.slots(config, background.load(path, {}))[0]
        went = pausepass.go_on_next(config, {queue for queue, count in busy.items()
                                             if count >= prwatch.at_once(config, queue)}, now)
        if not went:
            break
        said += went
    if said:
        background.tell(config, said)
    return said


def screen(name):
    """The pass's window as it shows now; "" when tmux cannot say."""
    import paneinput                                      # here: it imports background, which imports pausepass
    try:
        return paneinput.screen(name)
    except Exception:
        return ""
