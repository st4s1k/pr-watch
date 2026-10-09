"""My tickets on the dashboard (bin/tickets/: the read of Jira, the tab's words, Start and Build it): its addresses,
with who is on each ticket from the dashboard's side, {key: {kind: what}} (bin/tickets/who.py picks what the row
says), and what a start does outside the plugin (bin/ticketstart.py's ACTS: the session's launch, Build it through the
messenger, its end). Your PR that names the ticket's key, in its branch or its title (the cards the check read,
bin/cardread.py; the keys as bin/ticketkey.py finds them), the lowest number first, and whether it is a draft; a
Claude session of yours whose branch or name names the key (bin/devsession.py); your WORK.md for it in the tickets
folder (bin/ticketlabels.py: the folder named after the key); a teammate's open PR whose title names it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import cardread  # noqa: E402
import devsession  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import ticketkey  # noqa: E402
import ticketlabels  # noqa: E402
import ticketstart  # noqa: E402
from tickets import api as tickets  # noqa: E402


def named(where, *texts):
    """The ticket keys in these branches (where "branch") or names and titles (where "title")."""
    return [key for text in texts for key in ticketkey.keys(where, text)]


def from_cards(config, listed, fact):
    """{key: fact(repo name, pr)} of the open PRs the cards hold in each repo's `listed` list ("mine": yours, "prs":
    your teammates'), by the keys their branch or title names, the lowest number first."""
    found = {}
    for name, repo in sorted(cardread.load(config)["repos"].items()):
        for pr in sorted(repo.get(listed) or [], key=lambda one: one.get("number") or 0):
            for key in named("branch", pr.get("branch")) + named("title", pr.get("title")):
                found.setdefault(key, fact(name, pr))
    return found


def prs(config):
    """{key: {"pr": {repo, number, draft}}} of your open PRs the cards hold."""
    return from_cards(config, "mine", lambda name, pr: {"pr": {"repo": name, "number": pr["number"],
                                                               "draft": bool(pr.get("draft"))}})


def teammates(config):
    """{key: {"teammate": {repo, number, author}}} of your teammates' open PRs the cards hold."""
    return from_cards(config, "prs", lambda name, pr: {"teammate": {
        "repo": name, "number": pr["number"], "author": pr.get("authorName") or pr.get("author") or "a teammate"}})


def works(config):
    """{key: {"work": key}} of each ticket folder with a WORK.md in your tickets folder (tickets_dir)."""
    return {key: {"work": key} for key in ticketlabels.index(config.get("tickets_dir"))["tickets"]}


def sessions(config, found=None, look=None):
    """{key: {"session": its name}} of your Claude sessions: found, health.sessions(); look(folder): (repo, branch)."""
    look, on = look or (lambda folder: devsession.place(config, folder)), {}
    for one in devsession.yours(health.sessions() if found is None else found):
        name = one.get("name") or "a session of yours"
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


ROUTES = tickets.routes(prwatch.HOST, on, ticketstart.ACTS)   # GET /api/tickets; POST read, start, build
