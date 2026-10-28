"""A PR of yours seen by the watcher's check (bin/pr-watchd.py), the one place that decides: what it
means for the My PRs queue (bin/background.py). One never reviewed in private (new), one pushed since its review (a
private review), one whose title or description alone was edited at the head reviewed (a short pass on the text:
bin/myprs/textpass.py), one whose ticket changed in Jira since (a recheck that reads it again, with no wait for
your pushes: bin/selfticket.py), or one whose reference repo changed a file its review read (a short pass on the
change: bin/selfrefs.py) goes in line, decided as an event: the working hours, the size and daily limits, its
repo's Auto review; counted when "auto" (once in line). With automatic review or My PRs' Auto review off
(bin/minereview.py) none does, and nothing is marked seen: on again, the next check queues what came meanwhile."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import localreview  # noqa: E402
import minereview  # noqa: E402
import prwatch  # noqa: E402
import readsnow  # noqa: E402

EVENTS = {                                             # what selfnews.news() saw: its event's words, what it queues
    "new": ("new PR", "private review"),
    "pushed": ("pushed {head}", "private review"),
    "edited": ("title or description edited", "short pass on the title and description"),
    "ticket": ("ticket changed since its private review", "recheck"),
    "refs": ("reference repo changed since its private review", "short pass on the change"),
}


def seen(config, repo, number, head, lines, text=None):
    """The watcher saw `head` on a PR of yours (text None: no title and description read): one never reviewed here (new),
    or reviewed at another head (a push, unless of the work its review read before it, bin/localreview.py, or a rebase
    that changed no patch, bin/myprs/selfcarry.py) or with another title or description (`text`: an edit) goes in line.
    Once per head; a new one whose review runs or was asked for is left as it is, one in line takes the new head.
    Returns what to log."""
    if not background.active(config)[0] or not minereview.on(config):
        return []
    what = localreview.news(config, repo, number, head, text)
    if not what:
        return []
    key, tag = f"{repo['name']}#{number}", f"{repo['name']} PR {number}"
    waiting = (found := background.listing(config))["queue"].get(key)
    if what == "new":
        if (waiting or {}).get("asked") or (found["sessions"].get(key) or {}).get("phase") == "reviewing":
            return []
        what = "pushed" if waiting else what              # in line already: a push into its entry
    event, called = EVENTS[what]
    event = event.format(head=head[:7])
    kind = dict(private=True, pushed=what not in ("ticket", "refs"), head=head, text=text,
                text_only=what == "edited")                # bin/myprs/textpass.py
    read = readsnow.already_read(readsnow.reads_now(config, repo["name"], number), head, text)   # kept, never
    auto, words = prwatch.review_decision(config, repo, lines, author=repo["me"])   # shown: it runs only if that pass records nothing
    if auto:
        if (waiting or {}).get("why") != "auto":         # pushes into the entry in line: one pass, counted once
            prwatch.count_auto(config)
        said = background.queue(config, repo, number, lines, "auto", **kind)
        return [(f"{tag}: {event}: " + ("the running review already reads it" if read else f"{called} queued"),
                 None)] + said
    if words.startswith(prwatch.OUTSIDE):                 # a push at 07:58 and one at 08:02: one pass
        background.queue(config, repo, number, lines, "hours", **kind)
        return [(f"{tag}: {event}: {called} when the working hours start", None)]
    return [(f"{tag}: {event}: no private review: {background.why_not(config, repo, lines, words)}", None)]
