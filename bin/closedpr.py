#!/usr/bin/python3
"""A session's answer on a PR merged or closed is refused (ack, not-mine, reply, claim: bin/answers.py,
bin/threadreply.py, bin/claims.py): nothing changes, the command exits 1 and says where the ticket's open items are.

    api #193 is merged. Open for API-3937 in api: #195 f1–f4, #196 f1 f2, #197 f1.

GitHub says the PR's state, in one try (core.github.once()): a read that fails lets the answer go, as before. The
ticket's other PRs are your open ones in the same repo on the cards of the last check (bin/cardread.py) that name the
same ticket (bin/ticketsession.py of_pr()): another repo's are its own session's (bin/devsession/tiekey.py); their open items are
what an ack with no id would answer (bin/answers.py). The PR's own review (a reply from its window) is told only that
nothing changed: it answers for its own PR.

Why: on 2026-10-09 a ticket's session, told findings on three new PRs, answered with an ack on the PR it was started
for, merged an hour before with nothing open: the findings told stayed unanswered.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import cardread  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from core import github  # noqa: E402

WORDS = {"MERGED": "merged", "CLOSED": "closed"}      # GitHub's state of a PR no longer open: the word said
NUMBERED = re.compile(r"([a-z]+)(\d+)")               # an id that runs into a span: "f1", "f2"…


def state(repo, number, read=None):
    """GitHub's word for the PR ("merged", "closed") and its branch and title, or None: open, or not read."""
    try:
        pr = (read or github.once)(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                                   "state,headRefName,title")
    except Exception:                                 # offline, gh gone: the answer goes as before
        return None
    word = WORDS.get((pr or {}).get("state"))
    return {"word": word, "branch": pr.get("headRefName"), "title": pr.get("title")} if word else None


def span(kind, first, last):
    """One run of ids as said: "f1–f4" from three in a row, "f1 f2" below; an id with no number (first None) as it
    is."""
    if first is None:
        return kind
    if last - first >= 2:
        return f"{kind}{first}–{kind}{last}"
    return " ".join(f"{kind}{at}" for at in range(first, last + 1))


def spans(ids):
    """"f1–f4 f6 check:test" of ["f1", "f2", "f3", "f4", "f6", "check:test"], in their order."""
    runs = []                                         # [kind, first, last]: "f", 1, 4
    for one in ids:
        found = NUMBERED.fullmatch(one)
        kind, at = (found.group(1), int(found.group(2))) if found else (one, None)
        if at is not None and runs and runs[-1][0] == kind and runs[-1][2] == at - 1:
            runs[-1][2] = at
        else:
            runs.append([kind, at, at])
    return " ".join(span(*run) for run in runs)


def ticket_of(config, repo_name, number, facts):
    """The PR's ticket (ticketsession.of_pr()), from its private review, else from facts (its branch and title)."""
    return ticketsession.of_pr(config, repo_name, number, selfreview.read(config, repo_name, number) or facts)


def open_elsewhere(config, repo_name, number, keys):
    """[(PR number, its open ids)] of your other open PRs in the repo whose ticket shares one of keys."""
    import answers                                    # here: it imports this module
    found = []
    for pr in (cardread.load(config)["repos"].get(repo_name) or {}).get("mine") or []:
        other = pr.get("number")
        if other == number or not keys & ticket_of(config, repo_name, other, pr)["keys"]:
            continue
        ids = answers.ids_of(config, repo_name, other, "")    # what an ack with no id answers
        if ids:
            found.append((other, ids))
    return found


def refusal(config, repo, number, read=None, others=True):
    """What a session is told when it answers or claims for a PR merged or closed, or None while it is open (or its
    state does not read). others: where the ticket's open items are, for your side's session; the PR's review, which
    answers for its own PR only, is told just that nothing changed."""
    gone = state(repo, number, read)
    if not gone:
        return None
    said = f"{repo['name']} #{number} is {gone['word']}."
    ticket = ticket_of(config, repo["name"], number, gone)
    if not others or not ticket["ticket"] or ticket.get("fix"):   # a review, or the PR is its own ticket (a fix
        # session's: bin/fixsession.py): no other PR of it
        return f"{said} Nothing changed."
    elsewhere = open_elsewhere(config, repo["name"], number, ticket["keys"])
    where = f"{ticket['ticket']} in {repo['name']}"
    if not elsewhere:
        return f"{said} Nothing is open for {where}."
    return f"{said} Open for {where}: " + ", ".join(f"#{other} {spans(ids)}" for other, ids in elsewhere) + "."


def refuse(config, repo, number, others=True):
    """Exits 1 with refusal() printed when the PR is merged or closed; returns while it is open."""
    refused = refusal(config, repo, number, others=others)
    if refused:
        print(refused)
        sys.exit(1)
