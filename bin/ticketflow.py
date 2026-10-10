"""What My tickets' flow asks outside the tickets plugin (bin/tickets/flow.py: Facts): whether the working hours hold
now (its steps are automatic work), and what a draft PR of yours waits for before Ready: My PRs' private review of its
head and what it leaves open, read from the cards the check wrote and the review's record as Merge reads them
(bin/mergefacts.py), in Merge's own words (automerge's REVIEW). bin/ticketstart.py gives it to the watcher's turn
after each check."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
from automerge import api as automerge  # noqa: E402
from tickets import api as tickets  # noqa: E402

UNSEEN = "waits for its card"                          # the check has not read it, or its repo's read failed
UNREAD = "waits for a review of its last push"         # no private review of this head, or of this description


class Facts:
    """bin/tickets/flow.py's Facts, read from the state folder."""

    def working(self, config):
        return prwatch.working_hours(config, prwatch.clock().astimezone())["active"]

    def waits_for(self, config, pr):
        import background                                 # here: their imports are heavy, and the tab needs none
        import cardread
        import mergefacts
        repo, cards = tickets.watched(config, pr["repo"]), cardread.load(config)["repos"].get(pr["repo"]) or {}
        card = next((one for one in cards.get("mine") or [] if one.get("number") == pr["number"]), None)
        if not repo or not card or cards.get("error") or cards.get("stale"):
            return UNSEEN
        found = mergefacts.read(config, repo, card, background.listing(config))
        said = next((words(found) for holds, words in automerge.REVIEW if holds(found)), "")
        return said or ("" if found["reviewed"] else UNREAD)


FACTS = Facts()
