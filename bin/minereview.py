"""Auto review, Review in My PRs' flow (auto_review.mine.on, on unless turned off; the menu-bar panel's "Auto-review my
PRs"). Off, no private review of a PR of yours starts by itself: the watcher queues none for a new PR, a push or an
edit of the title or description (bin/mineevent.py), and the ones in line leave it at once (bin/reviews/switchoff.py),
or at their start (background.switched_off); a running one goes on. Review now on a card still runs one. On again,
each PR of yours new or pushed meanwhile goes in line at the next check, as after automatic review was off. Automatic
review off (auto_review.enabled) stops them all, yours too, but where a rule on your login turns it back on
(bin/autotakes.py).

The maintainer: "need an autoreview toggle near auto rebase for my prs"."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import shortpass  # noqa: E402

KEY = "auto_review.mine.on"                            # its settings.log key
OFF = "Auto review is off for My PRs"                  # why one does not start, in actions.log


def on(config):
    """Whether private reviews start by themselves (config as prwatch.expand() fills it)."""
    mine = (config.get("auto_review") or {}).get("mine")
    return not (isinstance(mine, dict) and mine.get("on") is False)


def stops(entry):
    """True for a queue entry the switch stops: a private review in line by itself, not one asked for with Review now,
    nor a short pass (not a review: its repo's Auto review stops it)."""
    return bool(entry.get("private")) and not entry.get("asked") and not shortpass.kind(entry)


def stopped(config, entry):
    """True for a queue entry the switch, off now, stops (its start drops it: background.switched_off)."""
    return not on(config) and stops(entry)
