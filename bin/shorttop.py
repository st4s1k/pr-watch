"""What the short passes (bin/shortpasses/) take from the top: this module is their Top (bin/shortpasses/top.py),
passed in by each caller (`shortpasses.run_looks(prwatch.HOST, shorttop, …)`). Each part is the top's until its owner
moves out: automatic review's decision and its daily count (prwatch), the queue, a PR's own folder and a session's
pass begun and over (bin/background.py). Each goes through its module at call time, so a test's patch reaches it.
Importing it registers the kinds (bin/shortpass.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import prwatch  # noqa: E402
import shortpass  # noqa: E402,F401  (the kinds the top registers)


def review_decision(config, repo, lines, author):
    return prwatch.review_decision(config, repo, lines, author=author)


def waits_for_hours(decision):
    return decision.startswith(prwatch.OUTSIDE)


def count_auto(config):
    return prwatch.count_auto(config)


def put_in_line(config, settings, repo, number, lines, why, private, short_pass):
    background.tell(config, background.queue(settings, repo, number, lines, why, private=private,
                                             short_pass=short_pass))


def own(config, repo_name, number):
    return background.home(config, background.session_name(repo_name, number))


def begun(config, session):
    background.begun(config, session)


def ended(config, session):
    background.ended(config, session)
