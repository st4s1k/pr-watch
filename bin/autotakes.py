"""Whether automatic review takes a queued PR by itself now (DECISIONS.md, "Settings resolve per repo and author"):
the Automatic review switch and a repo's Auto review are the lowest rules of their kind, judged for the PR's author
(prwatch.auto_off), so a more specific rule turns a PR back on where a switch is off. The author: its queue entry's,
else the one the cards keep (bin/authors.py); your own PR's private review: you. A Review now (the entry's "asked")
passes Only when you ask, whichever rule or switch says it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import authors  # noqa: E402
import prwatch  # noqa: E402

WORDS = {"off": "automatic review is off", "repo off": "Auto review is off for {}",   # why a PR leaves the line
         "rule": "a rule reviews it only when you ask"}
KEYS = {"off": "auto_review.enabled", "repo off": "repos.{}.auto_review"}            # the switch's settings.log key


def author(config, repo, entry):
    """The login of the queued PR's author, or None when it is not known (then only rules on anyone apply)."""
    if entry.get("private"):
        return repo.get("me")
    known = entry.get("author") or (authors.of_pr(config["state_dir"], repo["name"], entry.get("pr"), repo["host"])
                                    or {}).get("login")
    return known or None


def off(config, repo, entry):
    """"" while automatic review takes the entry's PR, or you asked for it (Review now); "off" (the Automatic review
    switch decides), "repo off" (its repo's Auto review) or "rule" (a rule) while it is Only when you ask."""
    return "" if entry.get("asked") else prwatch.auto_off(config, repo, author(config, repo, entry))


def reason(config, repo, entry):
    """Why the entry's PR does not start ("Auto review is off for api since 14:02"), "" while it may."""
    found = off(config, repo, entry)
    if not found:
        return ""
    import switchoff                                    # here: it imports this module
    key = KEYS.get(found)                               # a rule has no switch: no "since"
    return WORDS[found].format(repo["name"]) + (switchoff.since(config, key.format(repo["name"])) if key else "")
