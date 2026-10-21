"""Which ticket a PR names: a Jira key (ABC-123) in its branch, its title or its description, the team's own key
first. A PR that names none has no ticket to read: start-pass skips its review's Ticket step from the first status on
(skips(), bin/reviews/steps.py), and self-start tells a private review so (ticket_line()).

Why: the maintainer, on a PR with no ticket key anywhere: the lock said "reviewing: step 2 of 6, Ticket · reading the
ticket", and the finished one only "4 steps done, 2 skipped"."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import jirakey  # noqa: E402

KEY = re.compile(r"(?<![A-Za-z0-9])[A-Z][A-Z0-9_]+-\d+(?![A-Za-z0-9])")   # Jira's: the project's key, a number
BRANCH_KEY = re.compile(r"(?:^|/)([a-z][a-z0-9_]+-\d+)(?=[-_/.]|$)")   # in lower case, where a branch's part starts
NOT_TICKETS = {"AES", "CVE", "GH", "GHSA", "GO", "HTTP", "ISO", "JDK", "JEP", "PR", "PYSEC", "RFC", "RHSA", "RSA",
               "SHA", "SSL", "TLS", "UTF",                       # ids of other things: UTF-8, SHA-256, GHSA-…, JDK-21
               "BUGFIX", "CHORE", "FEAT", "FEATURE", "FIX", "HOTFIX", "JAVA", "NODE", "PYTHON", "RELEASE"}   # branches'
NO_TICKET, NO_TICKET_WHY = "no ticket", "no ticket named in the branch, title or description"


def team_key(team):
    """The project key the config's jira_team starts with ("ABC" of "ABC-Owls"), or None: a team name without one
    ("Owls") is no key."""
    found = re.match(r"\s*([A-Za-z][A-Za-z0-9_]*)-", team or "")
    return found.group(1).upper() if found else None


def keys(where, text):
    """The Jira keys in one place, in order, upper case; in a branch also the lower-case ones at the start of a part
    ("feature/abc-12-fix"). Ids of other things (NOT_TICKETS) are none."""
    found = KEY.findall(text or "") + ([key.upper() for key in BRANCH_KEY.findall(text or "")] if where == "branch" else [])
    return [key for key in found if key.split("-")[0] not in NOT_TICKETS]


def find(branch, title, body, team=""):
    """(key, where) of the ticket a PR names, where being "branch", "title" or "description"; None when it names none.
    The team's own key first, in any case (a branch is often lower case), then any Jira key."""
    places = (("branch", branch), ("title", title), ("description", body))
    own = team_key(team)
    if own:
        pattern = jirakey.standing(re.escape(own) + r"-\d+")
        for where, text in places:
            found = pattern.search(text or "")
            if found:
                return found.group(0).upper(), where
    for where, text in places:
        found = keys(where, text)
        if found:
            return found[0], where
    return None


def in_pr(config, pr):
    """find() for a PR as gh pr view gives it (headRefName, title, body), with the config's jira_team."""
    return find(pr.get("headRefName"), pr.get("title"), pr.get("body"), config.get("jira_team"))


def other_in_pr(config, pr, ticket):
    """(key, where) when the PR's branch and title name different tickets: the other one of the two than the ticket
    in_pr() kept; None when they agree, when only one names a key, or when the key came from the description."""
    if not ticket or ticket[1] not in ("branch", "title"):
        return None
    team = config.get("jira_team")
    found = (find(None, pr.get("title"), None, team) if ticket[1] == "branch"
             else find(pr.get("headRefName"), None, None, team))
    return found if found and found[0] != ticket[0] else None


def skips(ticket):
    """The steps the pass skips for it (bin/reviews/steps.py begin()): with no ticket, Ticket."""
    return {} if ticket else {"Ticket": {"short": NO_TICKET, "why": NO_TICKET_WHY}}


def ticket_line(ticket, steps=False, other=None):
    """What self-start (and start-pass, with `steps`) prints of it, for the session; `other`, from other_in_pr(), is
    the different ticket the PR's title (or branch) names."""
    if ticket:
        line = f"ticket: {ticket[0]} (named in the {ticket[1]})"
        return line if not other else (f"{line}; the {other[1]} names {other[0]}: read both and say in the review "
                                       "which one the change serves")
    return (f"ticket: none, {NO_TICKET_WHY}: there is no ticket to read; review the PR against its description"
            + (" (its Ticket step is skipped: the status file never names it)" if steps else ""))
