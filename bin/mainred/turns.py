"""Main's CI turning red, or green again, in one repo between two checks, and the words of its notification. From the
cards' mainCi (bin/mainci.py): only a settled state counts, red or green; running, no checks, never read and a read
that failed keep the last one. So a run again that fails again is no turn, and neither is main's first sight."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

SETTLED = ("red", "green")


def settled(ci, was):
    """Main's CI as settled now, red or green, from the cards' mainCi; was: as settled at the last check."""
    state = (ci or {}).get("state")
    return state if state in SETTLED and not (ci or {}).get("error") else was


def kept(ci, before, at):
    """What to keep of a repo's main for the next check: {"settled", "redSince"}; redSince: when it went red (mainci's
    own, kept across checks), else the check's time. before: what was kept (None: main's first sight)."""
    now = settled(ci, (before or {}).get("settled"))
    if now != "red":
        return {"settled": now, "redSince": None}
    return {"settled": now, "redSince": (ci or {}).get("redSince") or (before or {}).get("redSince") or at}


def told(said):
    """clock.when()'s words after "failed on main": "at 14:02", "yesterday 23:50", "on Sat 14:41"."""
    if ":" in said and " " not in said:
        return "at " + said
    return said if said.startswith(("yesterday", "tomorrow")) else "on " + said


def went_red(name, ci, at):
    """The notification of main gone red: the failing check, when it failed (as said at `at`, the check's time: "at
    14:02", or "yesterday 23:50" across midnight), a click opens its page."""
    first = ((ci or {}).get("failing") or [{}])[0]
    check = first.get("name") or "a check"
    when = " " + told(clock.when(first["at"], clock.parse_stamp(at))) if first.get("at") else ""
    return {"subtitle": f"{name}: main went red", "text": f"{check} failed on main{when}", "url": first.get("url")}


def green_again(name, red_since, at, url):
    """The notification of main green again after red: how long it was red. url: its repo's main on GitHub."""
    text = (f"red for {clock.span((clock.parse_stamp(at) - clock.parse_stamp(red_since)).total_seconds())}"
            if red_since else "its checks passed")
    return {"subtitle": f"{name}: main is green again", "text": text, "url": url}


def turn(name, ci, before, at, url):
    """(the notification of one repo's main, or None; what to keep of it). before: what was kept at the last check
    (None: main's first sight, no notification); at: this check's time; url: the repo's main on GitHub."""
    keep = kept(ci, before, at)
    was = (before or {}).get("settled")
    if before is None or keep["settled"] == was:
        return None, keep
    if keep["settled"] == "red":
        return went_red(name, ci, at), keep
    if was == "red":
        return green_again(name, before.get("redSince"), at, url), keep
    return None, keep
