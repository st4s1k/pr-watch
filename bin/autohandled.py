"""What automatic review does with a PR: decision() for its next event (others' PRs' cards); allowed(): no switch,
limit or rule keeps it from review (its repo's Auto review, its size, the daily limit, review_level "none"), whatever
the hour, as outside the working hours it waits for them; handled(): automatic review takes it by itself (sessions
start, and on your own PRs My PRs' Auto review is on). A card's review stages show after a review there only while
handled() (dashboard/ui/stageline/); in Manual too, where a Check now's check queues it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import minereview  # noqa: E402
import prwatch  # noqa: E402


def decision(config, entry, pr, done_today):
    """What automatic review would do for this PR's next event: {"auto": bool, "text": "auto" | "notify only (…)"}."""
    if not entry:
        return {"auto": False, "text": "notify only (repo not configured)"}
    auto, text = prwatch.review_decision(config, entry, pr.get("lines"), done_today, author=pr.get("author"))
    return {"auto": auto, "text": text}


def allowed(config, entry, pr, done_today=None):
    """True when no switch, limit or rule keeps the PR from automatic review, whatever the hour (outside the working
    hours it waits for them). entry: the repo's in config.json ({} or None: not watched); pr: the card ("lines",
    "level", "author": its rules)."""
    if not entry or pr.get("level") == "none":
        return False
    return prwatch.review_decision(config, entry, pr.get("lines"), done_today, hours=False, author=pr.get("author"))[0]


def handled(config, entry, pr, active, mine=False, done_today=None):
    """Whether automatic review takes the PR by itself: sessions start (active: background.active()'s first answer),
    on your own PRs My PRs' Auto review is on, and allowed()."""
    return bool(active) and (not mine or minereview.on(config)) and allowed(config, entry, pr, done_today)
