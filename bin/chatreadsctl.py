"""pr-watch-ctl.sh's code, board, prs and pr-checks: the reading words of the New ticket chat's session (bin/chatreads/),
run on the app's host with GitHub and Jira read through the watcher's and My tickets' own reads.
    chatreadsctl.py code|board|prs|pr-checks ..."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chatreads import api as chatreads  # noqa: E402
import cardread  # noqa: E402
from cards import api as cards  # noqa: E402
import prwatch  # noqa: E402
from tickets import api as tickets  # noqa: E402

PR_FIELDS = "number,title,author,headRefName,isDraft"
ONE_FIELDS = "number,title,author,headRefName,state,url"


class Reads:
    """What the words read outside their plugin, each the watcher's or My tickets' own call."""

    @staticmethod
    def issues(host, site, jql):
        return tickets.search.issues(host, site, {}, jql, ("assignee",))

    @staticmethod
    def project(config):
        return cards.ticketkey.team_key(config.get("jira_team"))

    quoted = staticmethod(tickets.testing.quoted)

    @staticmethod
    def open_prs(repo):
        return prwatch.open_prs(repo["host"], repo["repo"], PR_FIELDS, name=repo["name"], source=None)[0]

    @staticmethod
    def pr(repo, number):
        return prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", ONE_FIELDS) or {}

    @staticmethod
    def failing(repo, number):
        return cardread.ci_of(cardread.contexts(cardread.checks_of(repo, [number]).get(number)))["failing"]


if __name__ == "__main__":
    sys.exit(chatreads.run_ctl(prwatch.HOST, sys.argv[1:], Reads))
