"""The watcher's start while PR Watch is paused (bin/netpause/): the health check (bin/health/) every 30 s, at once for
Check now, and nothing else. Green ends the pause: the reviews it paused go on at once (bin/netpasses.py), and a check
starts at once, as Check now (prwatch.ask_check: not in Manual, where only Check now checks)."""
import contextlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
from netpause import api as netpause  # noqa: E402
import prwatch  # noqa: E402


def still_paused(config, now=None):
    """The watcher's start: True while PR Watch stays paused (nothing else runs in this start), False when it is not
    paused or the health check just came back green (the pause ended, and a check is asked for at once). Check now
    pressed while paused asks at once; red answers it (its flag goes: still no network)."""
    state_dir = config["state_dir"]
    if not netpause.on(state_dir):
        return False
    now, pressed = now or prwatch.clock(), os.path.join(state_dir, prwatch.CHECK_NOW_FILE)
    if not netpause.due(state_dir, now) and not os.path.exists(pressed):
        return True
    found = health.failing(prwatch.HOST, config, (netpause.current(state_dir) or {}).get("waitingFor") or [])
    netpause.tried(prwatch.HOST, state_dir, found, at=now.strftime(prwatch.STAMP))
    if found:
        with contextlib.suppress(OSError):
            os.remove(pressed)
        return True
    import netpasses                                   # here: it loads the review sessions' parts
    import pushfixes                                   # here: it loads the threads' parts
    from fixpush.api import netfail
    netpasses.go_on(config, now)                       # the reviews it paused go on, also in Manual
    netfail.go_on(pushfixes.FIX_TOP, config, now)      # a fix session's step that failed on the network: told again
    prwatch.ask_check(config)
    return False
