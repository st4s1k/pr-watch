#!/usr/bin/python3
"""Every open item on a My PRs card has an owner line: who is on it and since when. An item is an open finding or a
check that fails now ("check:<name>"). Its owner, the first of OWNERS that holds:

    "not mine"      the session said so (bin/answers.py): "API-7 says not mine, 12:39: "#199 is API-12's PR""
    "approval"      the session told waits on a prompt in its window (bin/promptwait.py): "Waits for your approval
                    in its window"
    "stuck"         told 20 min ago, no answer (bin/answerclock.py): "Stuck 22 min: API-12 has not answered · …"
    "review stuck"  your session's question, the review's answer 20 min late
    "on it"         the session took it (ack): "API-12 is on it · 3 min"
    "sent"          told, no answer yet: "Sent to API-12 at 14:52"
    "waits"         nobody to tell it to: "Waits for a session"

A finding marked or gone to you says where its debate stands instead (bin/settle/); a check judged flaky also says
PR Watch's re-run (bin/checksession/checktell.py, on the check itself); a check with its check session is "on it"
(bin/checksession/). The first item of a kind that asks something carries the
card's moves ("acts"): "approval" (Open terminal), "stuck" (Open its window, and where to switch the session: the
session's name on the card is the one place), "not mine" (Send … there), "waits" (Start a fix session, Give #N to it),
with the ids they move. A teammate's comment told to the session that waits for its word ("c14701",
bin/teamcomments/) has only the session's answer, "on it" or "not mine", and none of the moves. The page words each
kind (dashboard/ui/owner/).

Why: the maintainer (2026-10-08): "I see yellow and red, and I don't see anybody fixing it"; "ok" to the mockup in
which every open item says who is on it and since when.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from checksession.api import checktell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import selfreview  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

NOBODY = ("none", "ended", "not mine")                 # the telling line's states with no session to tell
ACTS = {"approval": "approval", "stuck": "stuck", "not mine": "not mine", "waits": "nobody"}   # a first item asks


def short(name, repo_name):
    """A session's name as an owner line says it: "API-12-web" in web is "API-12", and beside a session of the same
    name (health.label()) "API-12-web · web-2" is "API-12 · web-2"."""
    own, between, apart = str(name or "").partition(" · ")
    tail = f"-{repo_name}"
    own = own[:-len(tail)] if repo_name and own.endswith(tail) and len(own) > len(tail) else own
    return own + between + apart or "your session"


def open_items(review, quiet=(), failing=()):
    """The ids of the open items as the card shows them: the open findings (critical first, else as found; none
    marked or gone to you), then the checks failing now (failing: their names)."""
    found = [item for item in findingwords.open_findings(review) if str(item.get("id")) not in set(quiet)]
    return [str(item.get("id")) for item in sorted(found, key=lambda item: item.get("severity") != "critical")] \
        + [thread.check_id(name) for name in failing]


def open_now(config, repo_name, number):
    """open_items() of the PR now, as a set: its open findings (none marked or gone to you), its checks failing now."""
    review = selfreview.read(config, repo_name, number) or {}
    calm = settle.quiet(review.get("findings"), settle.of(config["state_dir"], repo_name, number))
    return set(open_items(review, calm, checktell.failing_names(config, repo_name, number)))


# ---------- each kind: its owner of an item, or None ----------

def facts(entry, comments=None):
    """What the owner kinds read of the PR's threads (entry): told (with the comments told, {label: when}), the
    answers, what your side owes and what the review's side owes."""
    return {"told": {**(entry.get("told") or {}), **(comments or {})}, "answers": thread.answers_of(entry),
            "owed": thread.owed(entry), "waiting": thread.waiting(entry)}


def answered(at, one):
    """The session's word on the item since it was told, or {}: {word, who, at, why}."""
    said, told = at["answers"].get(one) or {}, at["told"].get(one)
    return said if said and (not told or said.get("at", "") >= told) else {}


def late(at, side, one, since):
    """{since, nudged} when the side's clock turned the item stuck for this telling (since: when it was told)."""
    clock = at["clock"].get(side) or {}
    return {"since": since, "nudged": (clock.get("nudged_when") or {}).get(one)} \
        if since and (clock.get("stuck") or {}).get(one) == since else None


def not_mine(at, one):
    said = answered(at, one)
    return {"who": short(said.get("who"), at["repo"]), "at": said["at"], "why": said.get("why") or ""} \
        if said.get("word") == thread.NOT_MINE else None


def theirs(at, one):
    """True when the item waits on the session told: not answered yet, or taken (ack) with no question to the review
    since. One refused, or answered by a reply, waits on nobody there."""
    return one in at["owed"] or answered(at, one).get("word") == thread.ACK and one not in at["waiting"]


def approval(at, one):
    """{who, since} while the session told waits on a prompt in its window and the item waits on it (theirs()): it
    cannot answer before you do (bin/promptwait.py)."""
    waits = at["prompted"]
    return {"who": short(waits["name"], at["repo"]), "since": waits["since"]} if waits and theirs(at, one) else None


def stuck(at, one):
    found = late(at, "you", one, at["owed"].get(one))
    return dict(found, who=short(at["told_name"], at["repo"])) if found else None


def review_stuck(at, one):
    return late(at, "review", one, at["waiting"].get(one))


def on_it(at, one):
    said = answered(at, one)
    return {"who": short(said.get("who"), at["repo"]), "since": said["at"]} if said.get("word") == thread.ACK else None


def sent(at, one):
    return {"who": short(at["told_name"], at["repo"]), "at": at["owed"][one]} if one in at["owed"] else None


def waits(at, one):
    return {} if at["state"] in NOBODY and one not in at["told"] else None


OWNERS = (("not mine", not_mine), ("approval", approval), ("stuck", stuck), ("review stuck", review_stuck),
          ("on it", on_it), ("sent", sent), ("waits", waits))
COMMENT_OWNERS = (("not mine", not_mine), ("on it", on_it))   # a teammate's comment told: the session's answer alone


def owner(one, at, kinds=OWNERS):
    """One item's owner ({kind, …}), or None when the card says it some other way (its thread, its debate)."""
    return next((dict(found, kind=kind) for kind, find in kinds for found in [find(at, one)] if found is not None),
                None)


def of(repo_name, review, entry, clock, line, told_name=None, quiet=(), failing=(), comments=None, prompted=None,
       checking=None):
    """{item id: owner} of a card's open items, the first of each asking kind with its "acts" and the ids they move,
    then the comments'. entry: the PR's threads; clock: bin/answerclock.py's of(); line: the telling line
    (tellcard.card()), None when there is none; told_name: the session the last message went to (else the line's);
    quiet: the findings marked or gone to you; failing: the names of the checks failing now; comments: {label: when
    told} of the teammates' comments told that wait for the session's word (teamcomments.waiting()); prompted: the
    session told while it waits on a prompt in its window (promptwait.waiting()), else None; checking: the check
    session on the PR's check (checksession.owner(): {id, who, since}), else None: that check is its "on it"."""
    line, comments = line or {}, comments or {}
    at = {"repo": repo_name, **facts(entry, comments), "clock": clock, "state": line.get("state"), "prompted": prompted,
          "told_name": told_name or (line.get("name") if line.get("session") else None)}
    shown = {}
    for one in open_items(review, quiet, failing):
        found = {"kind": "on it", "who": checking["who"], "since": checking["since"]} \
            if checking and checking["id"] == one else owner(one, at)   # the check session's own name, not short()
        if found:
            shown[one] = found
    for kind, acts in ACTS.items():
        ids = [one for one, found in shown.items() if found["kind"] == kind]
        if ids:
            shown[ids[0]] = dict(shown[ids[0]], acts=acts, ids=ids)
    for one in comments:
        found = owner(one, at, COMMENT_OWNERS)
        if found:
            shown[one] = dict(found, comment=True)      # no moves: its line says the session's why itself
    return shown
