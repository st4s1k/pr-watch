#!/usr/bin/env python3
"""A PR sent to the front of a queue whose workers are all busy (Go first, Review now, a drag to the top, Resume on a
paused pass): the question "All 2 PR-review workers are busy. Start web #78 now?" and its three answers. The
maintainer: "if a job in the queue has no free worker to pick it up, and automatically it started reviewing a less
important PR, and I have a more urgent PR to review, should I say 'sorry, my app decided that it is not your turn'",
then "we could also have a dialog providing options of handling this situation, for example pause or increase worker
by 1". The rule settled for the working hours, "what you press runs now", goes for work already running: a pass that
started by itself yields to one you asked for.

- "pause": the review that started by itself last is paused (bin/pausepass.py) and the PR starts in its worker; when
  you asked for every review that runs, the one you asked for first.
- "add": one more worker of that queue, and the PR starts in it (the raise the workers' own question asks, with its
  quiet time: dashboard/workerask.py; past its ALWAYS_PAST that question still comes, with the cost).
- "wait": it waits at the front, as before.
auto_review.when_busy keeps an answer ("Do this every time": pause, add or wait; "ask", the default, asks each time);
Settings → Reviews changes it back. Only a press asks; an event never pauses anything."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from settings.api import one_of  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
WORKER, queue_of = _reviewqueues.WORKER, _reviewqueues.queue_of

CHOICES = [["ask", "Ask each time"], ["pause", "Pause the review that started by itself"],
           ["add", "Add another worker"], ["wait", "Wait at the front"]]
RULE = {"match": one_of(CHOICES), "choices": CHOICES,   # Settings → Reviews (bin/setup.py RULES)
        "rule": "Ask each time, Pause, Add another worker or Wait at the front"}
ANSWERS = ("pause", "add", "wait")


def when_busy(config):
    """auto_review.when_busy: "ask" (the default, and a value written by hand that is none of the choices), or the
    answer kept."""
    value = (config.get("auto_review") or {}).get("when_busy")
    return value if value in ANSWERS else "ask"


def queue_at_front(found, key):
    """The queue `key` is first in, from background.listing(): a queued PR the next free worker takes (place 1, no
    paused pass due before it), or a paused pass you sent to go on first; else None."""
    entry, session = found["queue"].get(key), found["sessions"].get(key) or {}
    if session.get("paused"):
        return queue_of(session) if session.get("resume") else None
    return queue_of(entry) if entry and entry.get("place") == 1 else None


def question(config, key):
    """The question for `key` ("web#78") while it is first in its queue and every worker of that queue is busy; None
    when it starts now, waits behind another, a review is pausing for it already, or the watcher is shut down. A paused
    pass whose turn came yields to it (pausepass.yields()): you pressed it later. {"key", "queue", "title", "sub", "pause":
    {"repo", "pr", "title", "text"} or None (no review that may be paused), "add": {"title", "text"} or None (at the
    most workers), "wait": {"title", "text"}}."""
    import background                                     # here, not at the top: background imports pausepass
    if prwatch.off_state(config):
        return None
    found = background.listing(config)
    queue = queue_at_front(found, key)
    if queue is None or len(found["runs"][queue]) < found["atOnce"][queue]:
        return None
    records = background.load(background.home(config, "sessions.json"), {}).values()
    if any(pausepass.held(record) and key in ((record.get("pausing") or {}).get("for"), record.get("madeWayFor"))
           for record in records):
        return None                                       # pressed again: one review makes way for it already
    n, short = found["atOnce"][queue], key.replace("#", " #")
    title = f"All {n} {WORKER[queue]} workers are busy" if n > 1 else f"The {WORKER[queue]} worker is busy"
    return {"key": key, "queue": queue, "title": title, "sub": f"Start {short} now?", "pause": pause_answer(config, queue),
            "add": None if n >= prwatch.AT_ONCE_MOST else {
                "title": "Add another worker and start it",
                "text": f"{n + 1} reviews at the same time: more of your usage at once."},
            "wait": {"title": "Wait at the front", "text": "It starts when a worker is free."}}


def pause_answer(config, queue):
    """The question's first answer: which review it pauses, in words; None when none may be."""
    import background
    found = pausepass.victim(config, queue)
    if found is None:
        return None
    record = found[1]
    short, since = f"{record['repo']} #{record['pr']}", background.hhmm(record["startedAt"])
    who = f"{short}, the one you asked for first, started at {since}" if record.get("asked") \
        else f"{short} started by itself at {since}"
    keeps = "Nothing of it is on GitHub." if record.get("private") else "Its lock stays on GitHub."
    return {"repo": record["repo"], "pr": int(record["pr"]), "title": f"Pause {short} and start it",
            "text": f"{who}. It keeps its work and goes on next, in its own session. {keeps}"}


def pause_for(config, key, by):
    """The answer "pause" for `key`: the review the question names now paused for it. Returns (ok, message, start:
    the caller runs the start step)."""
    asked = question(config, key)
    sent_first(config, key)
    if asked is None:                                     # a worker came free meanwhile, or another goes first
        return True, f"{key.replace('#', ' #')}: nothing to pause now", True
    if asked["pause"] is None:
        return False, "No review of that queue may be paused now: each one is pausing already", False
    return pausepass.pause(config, asked["pause"]["repo"], asked["pause"]["pr"], by, first=key)


def sent_first(config, key):
    """The PR an answer starts (pause, add), asked for from now as Go first marks it: a PR you dragged to the top was
    only placed, and its review would count as one that started by itself (the next one a question pauses). A paused
    pass or one asked for already: as it is."""
    import background
    entry = background.listing(config)["queue"].get(key)
    if entry and not entry.get("asked"):
        name, number = key.split("#")
        background.hurry(config, prwatch.find_repo(config, name), int(number), front=True)
