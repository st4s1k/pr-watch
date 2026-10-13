"""Claude's plan limit, met by a pass that runs. Claude Code then stops answering until the plan's window resets, and
says so once (bin/limitsaid.py reads it). Before this the pass sat until its time limit, was tried once more and
stalled the same way, while a teammate's PR stayed locked "Reviewing · step N of 6".

- turn(): background.settle_one()'s first step for a pass that runs. The first time it reads that answer, the pass
  ends as a stop ends it (bin/passstop.py: its window closed, its claim and lock off, the lock's dismissal saying
  why and when it goes on) and goes back in its queue at its place, with no try counted (a one more try stays one).
- From then on nothing starts until the reset it read, else for 1 h: holds(), the start step's check
  (background.tick()); until(), the card's "waits: your plan's limit · goes on about 03:00". Every pass of this Mac
  runs on its one Claude login, so one plan: one hold for every queue. A pass still running meets the limit on its
  own and ends the same way; a reset later than the hold's moves it. An answer read after its reset holds nothing.
- One record in Errors per reset, not per pass: the first pass that meets it writes it, the end of the hold marks it
  recovered.

Its file: <state_dir>/background/planlimit.json, {"until"} while it holds.

Why: the usage tab's design review, 2026-10-13: nothing in bin/ read Claude Code's own limit answer."""
import contextlib
import os
import sys
from datetime import timedelta, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core.files import locked  # noqa: E402
import limitsaid  # noqa: E402
import passstop  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402

FILE = "planlimit.json"
MESSAGE = "Your Claude plan's limit is reached: reviews wait for its reset"   # one key for every reset (no time in it)
HINT = "Nothing to do: reviews start again by themselves after the reset."
LOCK_OFF = "stopped by the Claude plan's limit; it goes on after the reset, about {at}"   # "Lock off: the review pass was …"
DAY_AWAY = timedelta(hours=20)                         # a reset this far: the lock names its day too


def turn(config, sessions, name, record, now):
    """None as usual; else what to log, when Claude Code answered the pass `name` with the plan's limit: the pass
    ended and back in line, every start held until the reset."""
    if pausepass.held(record):
        return None
    found = limitsaid.met(record, name)
    if not found:
        return None
    said, written = found
    background = pausepass.bg()
    until = limitsaid.reset_at(said, written or now)
    first, until = hold(config, until, now) if until > now else (False, now)   # read after its reset: no hold
    at = prwatch.when(stamp(until), now)
    note = passstop.stop(config, sessions, name, record, now, LOCK_OFF.format(at=shared(until, now)), "plan limit",
                         said)[0]
    repo = background.repo_of(config, record)
    if repo is not None:
        passstop.again(config, repo, record, retried=bool(record.get("retried")), at_its_place=True)
    tag = f"{record['repo']} PR {record['pr']}"
    if first:
        prwatch.report(background.SOURCE, "warning", MESSAGE, fix_hint=HINT, state_dir=config["state_dir"],
                       detail=f"Reviews go on about {at}. Claude Code said: {said}\nMet first by {tag} (tmux {name}).")
    then = f"queued again, it goes on about {at}" if repo else "not queued again: its repo left the config"
    return [(f"{tag}: {background.noun(record)} stopped: your Claude plan's limit is reached (tmux {name}){note}; "
             f"{then}", None)]


def shared(until, now):
    """The reset as every reader of the PR reads it: "18:00 UTC (21:00 GMT+3)"; when it is not within the day, with
    the weekday of each ("Mon 22:00 UTC (Tue 01:00 GMT+3)")."""
    said = reviews.utc_time(until)
    if until - now <= DAY_AWAY:
        return said
    return f"{until.astimezone(timezone.utc):%a} " + said.replace("(", f"({until.astimezone():%a} ", 1)


def hold(config, until, now):
    """Every start held until `until`, or the hold's own end when that is later. Returns (True when no hold ran: the
    first pass that met the limit, the end of the hold now)."""
    path = path_of(config)
    with locked(path):
        held = current(path)
        kept = prwatch.parse_stamp(held["until"]) if held else None
        if kept and kept > now and kept >= until:
            return False, kept
        prwatch.write_json(path, {"until": stamp(until)})
    return not (kept and kept > now), until


def holds(config, now):
    """True while the plan's limit holds every start. Once its reset came the hold ends: its file goes, its record in
    Errors is marked recovered, one line in actions.log."""
    path = path_of(config)
    if not os.path.exists(path):
        return False
    with locked(path):                                    # a new hold waits for this one's end: its record stays
        held = current(path)
        if held and prwatch.parse_stamp(held["until"]) > now:
            return True
        with contextlib.suppress(FileNotFoundError):     # another start step ended it meanwhile
            os.remove(path)
        if held:
            pausepass.bg().mended(config, MESSAGE)
            prwatch.log_action(config["state_dir"], "Your Claude plan's limit reset: reviews start again")
    return False


def until(config, now=None):
    """The stamp the plan's limit holds every start until, or None (the page's "goes on about 03:00")."""
    held = current(path_of(config))
    return held["until"] if held and prwatch.parse_stamp(held["until"]) > (now or prwatch.clock()) else None


def current(path):
    """The hold as its file has it; None when there is none, or it does not read."""
    held = reviews.load(path, {})
    try:
        return held if prwatch.parse_stamp(held["until"]) else None
    except (KeyError, TypeError, ValueError):
        return None


def path_of(config):
    return reviews.home(config, FILE)


def stamp(moment):
    return moment.astimezone(timezone.utc).strftime(prwatch.STAMP)
