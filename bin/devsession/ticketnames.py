#!/usr/bin/python3
"""Whether a branch or a session's name names a ticket (bin/ticketsession.py's choice of the ticket's session): its own
keys, its story's labels (bin/tickets/ticketlabels.py), or a key whose story is the ticket; and whether a session is named for
another story, so it is never PR Watch's pick for the ticket. A name's keys are never asked of Jira: "API-12" is a
session. Moved out of bin/ticketsession.py.
"""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from cards.api import ticketkey  # noqa: E402
from tickets.api import ticketlabels  # noqa: E402
from tickets.api import ticketroot  # noqa: E402


def names_it(config, ticket, where, text):
    """True when a branch (where "branch") or a session's name (where "title") names the ticket: its own keys, its
    story's labels, or a key whose story is the ticket (for a name only as far as named_story() knows: a name's keys
    are never asked of Jira, "API-12" is a session)."""
    if not ticket["ticket"]:
        return False
    found = ticketkey.keys(where, text)
    if (ticket["keys"] | set(ticketlabels.of(config, ticket["ticket"]))) & set(found):
        return True
    story = (lambda key: ticketroot.story(config, key)) if where == "branch" else \
        (lambda key: named_story(config, key))
    return any(story(key) == ticket["ticket"] for key in found)


def named_story(config, key):
    """The story a key-shaped name in a session's name stands for, as far as known with no Jira: a ticket folder's
    label or key (bin/tickets/ticketlabels.py), else a subtask the tickets folder or Jira's kept answers file under a story;
    else None (an epic's key, a key nothing knows: "API-12" is a session)."""
    folder = ticketlabels.story_of(config, key)
    if folder:
        return folder
    filed = ticketroot.known(config, key)
    return filed if filed != key else None


def story_known(config, ticket):
    """True when the PR's story is known with no Jira asked (its ticket folder, an export filed under it, Jira's kept
    answer), not only its own key standing in for it (Jira not answering, nothing filed yet)."""
    return any((ticketlabels.story_of(config, key) or ticketroot.known(config, key)) == ticket["ticket"]
               for key in ticket["keys"])


def for_another(config, ticket, name):
    """True when a session's name names another story and not the ticket: another story's label ("UPL-013") or key
    ("ABC-300"), once the PR's own story is known. Such a session is never PR Watch's pick for the ticket."""
    if not ticket["ticket"] or names_it(config, ticket, "title", name) or not story_known(config, ticket):
        return False
    return any(named_story(config, key) for key in ticketkey.keys("title", name))


def named_for_it(config, ticket, rows):
    """The rows whose session's name names the ticket (its story's label, its key or the PR's own)."""
    return [one for one in rows if names_it(config, ticket, "title", one.get("name"))]
