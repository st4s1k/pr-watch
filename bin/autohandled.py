"""What automatic review does with a PR: decision() for its next event (others' PRs' cards; after a repo's first look,
which reviews nothing by itself, its next push); allowed(): no switch, limit or rule keeps it from review (its repo's
Auto review, its size, the daily limit, review_level "none"), whatever the hour, as outside the working hours it
waits for them; handled(): automatic review takes another's PR by itself (sessions start). Its row's review line
shows the last review's result only while handled() (dashboard/ui/sessionline/); in Manual too, where a Check now's
check queues it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402

NEXT_PUSH = "from the next push (repo just added)"     # the card's "review: …" while its last event is the first look


def decision(config, entry, pr, done_today, events=()):
    """What automatic review would do for this PR's next event: {"auto": bool, "text": "auto" | NEXT_PUSH |
    "notify only (…)"}. events: the PR's events.log lines ([(time, reason, decision)], oldest first). The maintainer, on
    a repo just added: "why it is not starting, if higher overrides?": while its last one is the first look, an
    automatic review waits for its next push, not "auto". A push or any new event says what the rules say again."""
    if not entry:
        return {"auto": False, "text": "notify only (repo not configured)"}
    auto, text = prwatch.review_decision(config, entry, pr.get("lines"), done_today, author=pr.get("author"))
    if auto and events and events[-1][2] == prwatch.FIRST_LOOK:
        text = NEXT_PUSH
    return {"auto": auto, "text": text}


def allowed(config, entry, pr, done_today=None):
    """True when no switch, limit or rule keeps the PR from automatic review, whatever the hour (outside the working
    hours it waits for them). entry: the repo's in config.json ({} or None: not watched); pr: the card ("lines",
    "level", "author": its rules)."""
    if not entry or pr.get("level") == "none":
        return False
    return prwatch.review_decision(config, entry, pr.get("lines"), done_today, hours=False, author=pr.get("author"))[0]


def handled(config, entry, pr, active, done_today=None):
    """Whether automatic review takes the PR by itself: sessions start (active: background.active()'s first answer)
    and allowed()."""
    return bool(active) and allowed(config, entry, pr, done_today)
