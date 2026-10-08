"""What the pause says ("Paused · can't reach GitHub since 12:36"), and the words that mean the network: in a failure's
message, and on a review session's screen when Claude Code could not reach its servers."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.github import failure_kind  # noqa: E402
from core.log import one_line  # noqa: E402

NO_NETWORK = ("claude code is not logged in", "cannot reach its servers", "github did not answer")   # beside
                                                       # failure_kind's: Claude Code's login check, a lock's refresh
SCREEN_GONE = ("connection error", "request timed out", "enotfound", "econnreset", "etimedout", "econnrefused",
               "fetch failed")                         # in Claude Code's own "API Error" line
LAST_LINES = 12                                        # a session's screen: only its end says how it stopped
HINT = "Check the VPN or the network. PR Watch waits meanwhile and goes on by itself once it answers."


def offline(message):
    """True when a failure's message says the network: this Mac cannot reach GitHub (failure_kind "offline": a
    timeout, DNS, an HTML page where JSON was due) or Claude (Claude Code says it is not logged in when it cannot
    reach its servers). Its message only: a detail's traceback or a repo's name says nothing about the network."""
    low = one_line(message).lower()
    return failure_kind(message) == "offline" or any(word in low for word in NO_NETWORK)


def cut_off(screen):
    """True when the end of a review session's screen holds Claude Code's own "API Error" line for a connection that
    failed (a line that starts with it), and it no longer tries again by itself ("Retrying in 5 s" is still its own
    try). A diff, a tool's output or Claude's own words that name a connection error are not that line."""
    lines = [line.lower().lstrip(" ⎿⏺│") for line in str(screen or "").splitlines() if line.strip()][-LAST_LINES:]
    found = [line for line in lines if line.startswith("unable to connect to api")
             or line.startswith("api error") and any(word in line for word in SCREEN_GONE)]
    return bool(found) and "retrying" not in found[-1]


def names(waiting):
    """"GitHub", "Claude", or "GitHub and Claude"."""
    return " and ".join(name for name in ("GitHub", "Claude") if name in (waiting or [])) or "GitHub"


def text(paused, now=None):
    """The one line: "Paused · can't reach GitHub since 12:36"."""
    return f"Paused · can't reach {names(paused.get('waitingFor'))} since {clock.when(paused['since'], now)}"


def chip(paused, now=None):
    """The dashboard's chip and the panel's line while paused (dashboard/server.py health_of): amber, never an error."""
    waiting = names(paused.get("waitingFor"))
    return {"level": "amber", "kind": "offline", "text": text(paused, now), "since": paused["since"],
            "detail": f"PR Watch waits: checks, reviews, rebases and the update check. It goes on by itself once "
                      f"{waiting} {'answer' if ' and ' in waiting else 'answers'} again.\n{HINT}"}
