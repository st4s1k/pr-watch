#!/usr/bin/python3
"""A new PR of yours meets its ticket's choice (bin/threadcarry.py forget()): Start's dialog said "Fully automatic" or
"Build it, then I decide" (bin/tickets/automode.py). A PR first seen at a check names its ticket (bin/cards/ticketkey.py);
the ticket's story takes the PR into its record, and when it is Fully automatic the PR's Auto-fix and Auto-push start
on, so its findings reach its session with nobody pressing anything. Any other new PR starts with both off: you read
its findings first and turn Auto-fix on in My PRs. The PRs open at the first check are not new: they keep what they
had (bin/myprs/autofix.py meet()).
"""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import log  # noqa: E402
from cards.api import ticketkey  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from thread import api as thread  # noqa: E402
from tickets import api as tickets  # noqa: E402


def full_of(config, repos):
    """The "<repo>#<PR>" of the new PRs in `repos` (each with "name" and "mine") whose ticket is Fully automatic; each
    new PR that names a ticket of a story PR Watch's session is on is taken into the story's record."""
    known, full = set(myprs.known_auto_fixes(config)), set()
    for repo in repos:
        named = {}
        for pr in repo["mine"] or []:
            found = None if thread.key_of(repo["name"], pr["number"]) in known else \
                ticketkey.find(pr.get("branch"), pr.get("title"), None, config.get("jira_team"))
            if found:
                named[pr["number"]] = {found[0]}
        full |= tickets.adopt_prs(config["state_dir"], repo["name"], named)
    return full


def meet(config, repos):
    """Your open PRs in `repos` met at a check: each new one's Auto-fix on when its ticket is Fully automatic, its
    Auto-push on then too and off for any other new PR."""
    full = full_of(config, repos)
    pairs = [(repo["name"], pr["number"]) for repo in repos for pr in repo["mine"] or []]
    for key in sorted(myprs.meet_auto_fixes(config, pairs, full)):
        fixpush.change(config["state_dir"], *thread.pr_of(key), {"stay": None if key in full else True})


def switch(config, keys, on):
    """The card's Fully automatic switch (bin/ticketstart.py ACTS): Auto-fix and Auto-push of the PRs `keys`
    ("<repo>#<PR>") set to `on`, for each one still open (its Auto-fix is kept: a merged PR's switches are dropped);
    each flip a line in settings.log."""
    state_dir, open_prs = config["state_dir"], set(myprs.known_auto_fixes(config))
    for key in (key for key in keys if key in open_prs):
        repo_name, number = thread.pr_of(key)
        myprs.put_auto_fix(config, repo_name, number, on, myprs.FULLY_AUTOMATIC)   # type: ignore[arg-type]
        fixpush.put(state_dir, repo_name, number, on, myprs.FULLY_AUTOMATIC,
                    lambda line: log.log_action(state_dir, line, log.SETTINGS_LOG))
