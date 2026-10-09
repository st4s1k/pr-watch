"""My tickets on the dashboard (bin/tickets/: the read of Jira and the tab's words): its two addresses, with what is on
each ticket now from the dashboard's side. Your PR that names the ticket's key, in its branch or its title (the cards
the check read, bin/cardread.py; the keys as bin/ticketkey.py finds them), the lowest number first; else a Claude
session of yours on it, whose branch or name names the key (bin/devsession.py). A PR comes before a session."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import cardread  # noqa: E402
import devsession  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import ticketkey  # noqa: E402
from tickets import api as tickets  # noqa: E402


def named(where, *texts):
    """The ticket keys in these branches (where "branch") or names and titles (where "title")."""
    return [key for text in texts for key in ticketkey.keys(where, text)]


def prs(config):
    """{key: {"pr": {repo, number}}} of your open PRs the cards hold."""
    found = {}
    cards = cardread.load(config)["repos"]
    for name, repo in sorted(cards.items()):
        for pr in sorted(repo.get("mine") or [], key=lambda one: one.get("number") or 0):
            for key in named("branch", pr.get("branch")) + named("title", pr.get("title")):
                found.setdefault(key, {"pr": {"repo": name, "number": pr["number"]}})
    return found


def sessions(config, found=None, look=None):
    """{key: {"session": its name}} of your Claude sessions: found, health.sessions(); look(folder): (repo, branch)."""
    look, on = look or (lambda folder: devsession.place(config, folder)), {}
    for one in devsession.yours(health.sessions() if found is None else found):
        name = one.get("name") or "a session of yours"
        for key in named("branch", look(one["cwd"])[1]) + named("title", one.get("name")):
            on.setdefault(key, {"session": name})
    return on


def on(config):
    """What is on each ticket: your PR, else your session. A session list that does not read leaves the PRs."""
    try:
        listed = sessions(config)
    except Exception:                                     # Claude Code's list mid-write: the next read has it
        listed = {}
    return dict(listed, **prs(config))


ROUTES = tickets.routes(prwatch.HOST, on)              # GET /api/tickets, POST /api/tickets/read
