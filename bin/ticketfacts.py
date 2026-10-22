"""Who is on each ticket from PR Watch's side, {key: {kind: what}} (bin/tickets/who.py picks what the row says): your PR
that names the ticket's key, in its branch or its title (the cards the check read, bin/cardread.py; the keys as
bin/cards/ticketkey.py finds them), the lowest number first, whether it is a draft, its base, the repo's default branch and its checks' state; a Claude session of yours whose
branch or name names the key (bin/devsession/devsession.py); your WORK.md for it in the tickets folder (bin/tickets/ticketlabels.py: the
folder named after the key); a teammate's open PR whose title names it. The tab asks it (dashboard/mytickets.py), and so
does the watcher's turn after a check, before a story's next subtask starts (bin/ticketstart.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cardread  # noqa: E402
from devsession.api import devsession  # noqa: E402
from health import api as health  # noqa: E402
from cards.api import ticketkey  # noqa: E402
from tickets.api import ticketlabels  # noqa: E402


def named(where, *texts):
    """The ticket keys in these branches (where "branch") or names and titles (where "title")."""
    return [key for text in texts for key in ticketkey.keys(where, text)]


def from_cards(config, listed, fact):
    """{key: fact(repo name, pr, the repo's default branch)} of the open PRs the cards hold in each repo's `listed`
    list ("mine": yours, "prs": your teammates'), by the keys their branch or title names, the lowest number first."""
    found = {}
    for name, repo in sorted(cardread.load(config)["repos"].items()):
        for pr in sorted(repo.get(listed) or [], key=lambda one: one.get("number") or 0):
            for key in named("branch", pr.get("branch")) + named("title", pr.get("title")):
                found.setdefault(key, fact(name, pr, repo.get("branch")))
    return found


def mine(name, pr, main):
    """{"pr": {repo, number, draft, base, main, checks}}: checks, the state of its checks as the check read them
    (cardread.ci_of: "green" when at least one ran and all passed); None when not read."""
    return {"pr": {"repo": name, "number": pr["number"], "draft": bool(pr.get("draft")), "base": pr.get("base"),
                   "main": main, "checks": (pr.get("ci") or {}).get("state")}}


def prs(config):
    """{key: mine()} of your open PRs the cards hold."""
    return from_cards(config, "mine", mine)


def teammates(config):
    """{key: {"teammate": {repo, number, author}}} of your teammates' open PRs the cards hold."""
    return from_cards(config, "prs", lambda name, pr, main: {"teammate": {
        "repo": name, "number": pr["number"], "author": pr.get("authorName") or pr.get("author") or "a teammate"}})


def works(config):
    """{key: {"work": key}} of each ticket folder with a WORK.md in your tickets folder (tickets_dir)."""
    return {key: {"work": key} for key in ticketlabels.index(config.get("tickets_dir"))["tickets"]}


def sessions(config, found=None, look=None):
    """{key: {"session": its name}} of your Claude sessions: found, health.sessions(); look(folder): (repo, branch)."""
    look, on = look or (lambda folder: devsession.place(config, folder)), {}
    for one in devsession.yours(health.sessions() if found is None else found):
        name = health.label(one, "a session of yours")
        for key in named("branch", look(one["cwd"])[1]) + named("title", one.get("name")):
            on.setdefault(key, {"session": name})
    return on


def on(config):
    """Who is on each ticket: {key: {kind: what}}. A session list that does not read leaves the rest."""
    try:
        listed = sessions(config)
    except Exception:                                     # Claude Code's list mid-write: the next read has it
        listed = {}
    found = {}
    for part in (prs(config), listed, works(config), teammates(config)):
        for key, facts in part.items():
            found.setdefault(key, {}).update(facts)
    return found
