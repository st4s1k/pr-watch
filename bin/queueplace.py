"""What Review now and Go first answer (bin/background.py review_now(), review_mine()): the PR's place in its own
queue (PR reviews or My PRs) and when it starts: "web #78 is 2nd in the queue: it starts at the first check after
web #77", "web #78 moved to the front; ...", or "review starting in the background" with a free worker."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import preparing  # noqa: E402
import prwatch  # noqa: E402
from core.words import ordinal  # noqa: E402
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
queue_of = _reviewqueues.queue_of


def next_start(config, key, short, first):
    """Review now's (message, start) for a PR just put in line: its place there, in press order behind the PRs
    asked for before it (Review now on several cards)."""
    if prwatch.off_state(config):
        return f"{short} is queued: its review starts at {first} after you power the watcher on", False
    import background                                     # here, not at the top: background imports this module
    found = background.listing(config)
    mine = found["queue"].get(key) or {}
    place, queue = mine.get("place") or 1, queue_of(mine)   # its place counts in its own queue
    ahead = [other.replace("#", " #") for other, entry in found["queue"].items()
             if entry.get("place") == place - 1 and queue_of(entry) == queue]
    if mine.get("planUntil"):                             # Claude's plan limit (bin/planlimit.py): none starts
        return f"{short} is queued: it waits for your Claude plan's limit and starts about " \
               f"{prwatch.when(mine['planUntil'])}, after its reset", False
    if mine.get("usageWait"):                             # a limit of the Usage tab (bin/reviews/usagehold.py)
        return f"{short} is queued: it waits for its {mine['usageWait']['limit']} and starts about " \
               f"{prwatch.when(mine['usageWait']['until'])}", False
    if mine.get("folderBusy"):                            # your folder takes one pass at a time
        return (f"{short} is queued: it starts at {first} after {mine['folderBusy'].replace('#', ' #')}, which works "
                f"in {key.split('#')[0]}'s own folder"), False
    free = found["atOnce"][queue] - len(found["runs"][queue])   # its queue's slots that no pass takes
    start = free > 0 and not preparing.starting(config)   # starting: another PR's clone or fetch runs
    if place <= free and start:
        return f"{short}: review starting in the background", True
    if place > 1 and ahead:
        return f"{short} is {ordinal(place)} in the queue: it starts at {first} after {ahead[0]}", start
    if free <= 0:
        runs = "the review that runs now" if found["atOnce"][queue] == 1 else \
            f"one of the {found['atOnce'][queue]} reviews that run now"
        return f"{short} is first in the queue: it starts at {first} after {runs}", False
    return f"{short} is first in the queue: it starts at {first} after the review starting now", False


def fronted(said, short):
    """next_start()'s (message, start) for a PR Go first sent to the front: "web #78 moved to the front; it is 2nd
    in the queue: it starts at the first check after web #77"."""
    message, start = said
    rest = message[len(short):]
    if rest.startswith(" is "):                           # "web #78 is 2nd in the queue: it starts ..."
        return f"{short} moved to the front; it{rest}", start
    return f"{short} moved to the front: {rest.lstrip(': ')}", start
