"""The network pause: PR Watch waits while it can't reach GitHub or Claude, and goes on by itself when the health check
is green (README.md beside it: what it takes, what it gives, the files it owns). The maintainer, 2026-10-06: "if
connection disappears assume it's paused, to avoid a multitude of errors", "resumed automatically if healthcheck is
green".

register(host) plugs it in. The rest is what other parts may call: the functions that need the host take it first."""
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from errors import api as errors_api  # noqa: E402
from netpause import pause, words  # noqa: E402

NETWORK = "network"                                    # the Errors panel's source of a place this Mac cannot reach
OFFLINE = "offline:"                                   # the group of such a record: "offline:<host>" (prwatch.network_failure)
CLAUDE = OFFLINE + "Claude"                            # the group of Claude's, when its servers do not answer
NOT_A_PAUSE = ("update check",)                        # places whose failure alone pauses nothing: the releases' host
                                                       # need not be a repo's (bin/update.py)
DROP_BEFORE = timedelta(minutes=10)                    # a failure this long before the pause began is the drop's too
# read, no host needed
on, current, due, ended = pause.on, pause.current, pause.due, pause.ended
offline, cut_off, text, chip, names, HINT = (words.offline, words.cut_off, words.text, words.chip, words.names,
                                             words.HINT)


def register(host):
    """Keeps out each failure the pause stands for (errors.held): the first failure of a check that cannot reach a
    place pauses, and is the pause's one record for that place."""
    host.on("errors.held", lambda *args, **fields: kept_out(host, *args, **fields))


def kept_out(host, source, severity, message, detail=None, fix_hint=None, link=None, state_dir=None, at=None,
             repo=None, recovers=False, quiet=False, group=None):
    """True keeps a failure out of errors.log. A place this Mac cannot reach (a "network" record of an offline group)
    pauses PR Watch: the first record of each place in a pause is written (info: no notification), any more are not.
    While paused, any failure whose message says the network is not written either: the pause stands for it."""
    try:
        state_dir = state_dir or host.config()["state_dir"]
        paused = pause.on(state_dir)
        if source == NETWORK and str(group or "").startswith(OFFLINE) and repo not in NOT_A_PAUSE:
            what = "Claude" if group == CLAUDE else "GitHub"
            began, first = pause.begin(state_dir, what, group, at or host.clock().strftime(clock.STAMP))
            if began:
                host.log(state_dir, f"paused: can't reach {what}; checks, reviews, rebases and the update check "
                                    "wait until the health check is green")
            return not first
        return paused and offline(message)
    except Exception:                                   # reporting never breaks the caller: written as before
        return False


def pause_for_claude(host, state_dir, why):
    """Claude's servers do not answer (bin/healthcheck.py asked): the pause, waiting for Claude, and its one record."""
    host.report(NETWORK, "info", "Can't reach Claude from this Mac · check the VPN or the network", detail=why,
                fix_hint=HINT, state_dir=state_dir, recovers=True, group=CLAUDE)


def tried(host, state_dir, failing, at=None):
    """A health check while paused found `failing` (what did not answer): it stays paused, or (none) the pause ends.
    Returns what the pause was when this ended it, else None."""
    at = at or host.clock().strftime(clock.STAMP)
    if failing:
        pause.tried(state_dir, at, failing)
        return None
    return end(host, state_dir, at)


def end(host, state_dir, at=None):
    """The pause ends: its records close, and so do the failures the drop left (open, not critical, seen since a little
    before it began, whose message says the network); one line in actions.log. Returns what it was, None when there
    was none."""
    at = at or host.clock().strftime(clock.STAMP)
    was = pause.end(state_dir, at)
    if not was:
        return None
    since = (clock.parse_stamp(was["since"]) - DROP_BEFORE).strftime(clock.STAMP)
    errors_api.recovered_if(host, state_dir, lambda record: record.get("severity") != "critical"
                            and (record.get("lastSeen") or "") >= since and offline(record.get("message") or ""), at=at)
    host.log(state_dir, f"went on: {names(was.get('waitingFor'))} answered again (paused since "
                        f"{clock.when(was['since'], host.clock())})")
    return was


def counted_from(state_dir):
    """What a review pass keeps at its start to count its time (uncounted()): how long the Mac slept and PR Watch was
    paused so far."""
    return {"sleptAt": round(clock.slept(), 1), "pausedAt": round(pause.paused_awake(state_dir), 1)}


def uncounted(record, state_dir):
    """The seconds since a pass's start that do not count toward its time limit: the Mac asleep (the maintainer: "what
    if mac goes to sleep"), PR Watch paused. 0 for a pass started before they were kept."""
    if "sleptAt" not in record:
        return 0.0
    return max(0.0, clock.slept() - float(record["sleptAt"])) \
        + max(0.0, pause.paused_awake(state_dir) - float(record.get("pausedAt") or 0))
