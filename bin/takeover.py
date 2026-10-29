#!/usr/bin/python3
"""PR Watch's own session takes a PR from yours. With a PR's Auto-fix on and work open (work(): its open findings, or
a teammate's comment that waits for a session), Auto-fix starts its own session for the PR's ticket (bin/devstart.py)
when nobody is on the ticket (as before), when the ticket's session, one of yours, was seen gone, both after WAIT in
which a session may claim it (bin/devsession/claimwait.py), or when it has not answered an item told to it since it has the
ticket, open now, for WAIT (no reply, ack or not-mine: bin/answerclock.py's clock, whose reminder it replaces then);
never while a prompt in its window holds it (bin/promptwait.py): it waits for you.
A PR of a story that builds by itself (bin/fixsession.py) gets its own fix session at once, with no wait for a claim.
A session Auto-fix started (its ticket's record claimed "start") is never taken from, and one that ended by itself is
not started again by itself, except a PR's own fix session of a Fully automatic ticket: it starts again when work
came that the ended one did not take (newer()). The one it starts has the ticket in its repo from its launch (handover()); for every PR of
the ticket there, the failing checks yours was told and the teammates' comments that wait for a word go to it again, and
the carry holds what goes to your side until it is first seen running (bin/threadcarry.py). Its card line: "PR Watch's
own session fixes this: no session of yours answered in 10 min".

While a session Auto-fix started has the ticket, another session that claims one of its PRs or answers for one (ack,
not-mine, a reply, a word on a teammate's comment) is told it is taken (refusal()): one writer on a branch. You can
still give the ticket to a session of yours on the card (its name's menu): the one Auto-fix started is then told it no
longer has it, its own claims and answers are refused from then on, and its window closes (bin/devend.py).

Why: the maintainer (2026-10-09), on a PR whose session had ended overnight while a comment waited for the morning:
"do we need a dev session when we have those turned on", then "go with your pick" (DECISIONS: "Auto-push needs no dev
session").
"""
import os
import sys
from datetime import timedelta
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
import answerclock  # noqa: E402
from checksession.api import checktell  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import owners  # noqa: E402
import promptwait  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from health import api as health  # noqa: E402
from handed import api as handed  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
WAIT = answerclock.NUDGE                               # no answer that long: PR Watch's own session takes the PR
NOBODY = "nobody was on it"                            # why it starts: actions.log, its first prompt, "taken"
QUIET = "no session of yours answered in 10 min"       # the card's, after "PR Watch's own session fixes this: "
QUIET_SAID = "{name}, the person's session, did not answer in 10 min"   # the same, said to a session
GONE = "{name} ended"
TAKEN = ("{repo} #{pr} is taken: PR Watch's own session fixes it now, because {why}. Leave {branch} to it: change "
         "nothing there and answer nothing for it. The person can give it back to you on its My PRs card.")
GAVE = ("card", "session")                             # the ticket's record's "claimed": you gave it, or it claimed it
GIVEN = ("{label} is no longer yours: the person gave it to {name}, a session of theirs, on its My PRs card. Stop "
         "now: change nothing more on its branches and answer nothing for it. PR Watch closes this window.")
AGAIN = "started again · {waits}"                      # the card's, for a fix session started again with work waiting
AGAIN_WITHIN = timedelta(minutes=30)                   # started again and ended within this: the ticket asks
COMMENTS = "Teammates' comments wait for you ({labels}): pr-watch tells you each one next, with what to do."


def open_ids(config, repo_name, number, review):
    """The ids of the PR's open findings, none gone to you (bin/settle/)."""
    work_now = settle.work(review or {}, settle.of(config["state_dir"], repo_name, number))
    return [str(item.get("id")) for item in findingwords.open_findings(work_now)]


def comments(config, repo_name, number):
    """The labels of the PR's teammates' comments that wait for a session: told to none yet, or told with no word."""
    pending = teamcomments.pending(config["state_dir"], repo_name, number)
    return pending + [one for one in teamcomments.waiting(config["state_dir"], repo_name, number) if one not in pending]


def changes(config, repo_name, number):
    """The ids of the changes handed to the PR's session not done yet (bin/handed/: Solve's conflict among them)."""
    return [one for one, change in handed.of(config["state_dir"], repo_name, number).items() if not change.get("done")]


def work(config, repo_name, number, review):
    """What a session started for the PR fixes: its open findings' ids, its comments' labels (comments()), then the
    changes handed to it (changes())."""
    return open_ids(config, repo_name, number, review) + comments(config, repo_name, number) \
        + changes(config, repo_name, number)


def mine(own, started):
    """True when the ticket's record `own` is a session Auto-fix started: claimed "start", or the one its record in
    bin/devstart.py (`started`) names (one started before the mark)."""
    return own.get("claimed") == ticketsession.STARTED or bool(own.get("session")) \
        and own.get("session") == started.get("session")


def counted(config, repo_name, number, own):
    """{item id: when told}: what your side owes that the clock counts for the takeover: the items told to the ticket's
    session (`own`) since it has the ticket, while it is the one told and you did not stop telling it."""
    tell = devtell.of(config, repo_name, number)
    told = (tell.get("told") or {}).get("session")
    if not own.get("session") or told != own["session"] or devtell.stopped_for(tell, told):
        return {}
    return {one: at for one, at in thread.owed(thread.of(config["state_dir"], repo_name, number)).items()
            if at >= own.get("at", "")}


def owes(config, repo_name, number, own, now, found=None):
    """True when the ticket's session (`own`) has owed an answer for WAIT or longer on an item open now (counted()).
    Never while a prompt in its window holds it (bin/promptwait.py): it waits for you, and its items count again from
    when the prompt ends (answerclock.counted_from()). found: Claude Code's session list, read when None."""
    owed = counted(config, repo_name, number, own)
    start = answerclock.counted_from(answerclock.of(config, repo_name, number).get("you") or {}, owed)
    late = {one for one in owed if now - prwatch.parse_stamp(start[one]) >= WAIT}
    if not late or promptwait.waiting(config, repo_name, number, found):
        return False
    return bool(late & owners.open_now(config, repo_name, number))


# ---------- whether it starts ----------

def need(config, repo_name, number, review, chosen, ticket, started, now, found=None):
    """Why the PR's ticket wants PR Watch's own session now, or None: {"why": the card's words, "said": a session's,
    "wait": a session may claim it first (bin/devsession/claimwait.py), "takes": it takes the ticket from a session of yours}. The
    PR's Auto-fix is on (the caller's). chosen: ticketsession.chosen(); ticket: its key; started: the ticket's record
    in bin/devstart.py; found: the turn's Claude Code session list, read when None."""
    own = ticketsession.read(config).get(ticket) or {}
    if not chosen["sessions"] and not chosen["ended"]:
        start = {"why": NOBODY, "said": NOBODY, "wait": not chosen.get("fix"), "takes": False}   # a PR's own fix
        # session (bin/fixsession.py): nobody else is to claim it, so it starts at once
    elif mine(own, started):
        waits = left(config, repo_name, number, review)
        if not (chosen.get("fix") and chosen["ended"] and (started.get("bootEnded") or waits or newer(
                config, repo_name, number, review, started, chosen["ended"]["at"]))) or quick_again(started, chosen):
            return None           # its own: never taken from, started again by waits, newer() or after a restart of the Mac
        gone = AGAIN.format(waits=", ".join(waits)) if waits else GONE.format(name=chosen["ended"]["name"])
        start = {"why": gone, "said": gone, "wait": False, "takes": False, "again": True, "waits": waits}
    elif chosen["ended"]:
        gone = GONE.format(name=chosen["ended"]["name"])
        start = {"why": gone, "said": gone, "wait": True, "takes": True}
    elif owes(config, repo_name, number, own, now, found):
        start = {"why": QUIET, "said": QUIET_SAID.format(name=own.get("name") or devtell.UNNAMED), "wait": False,
                 "takes": True}
    else:
        return None
    return start if work(config, repo_name, number, review) or start.get("waits") \
        or chosen.get("fix") and checks(config, repo_name, number) else None


def left(config, repo_name, number, review):
    """What waits on the PR when its fix session ended, in the card's words: a staged fix, open
    items (work()). [] for none. The maintainer, 2026-10-27: "restart if work is waiting"."""
    staged = any(item.get("mark") == selfreview.LOCALLY for item in (review or {}).get("findings") or [])
    open_work = work(config, repo_name, number, review)
    return (["a staged fix"] if staged else []) + ([f"{len(open_work)} open item{'' if len(open_work) == 1 else 's'}"]
                                                  if open_work else [])


def quick_again(started, chosen):
    """True when the session `started` records is one started again that ended (chosen["ended"]) within AGAIN_WITHIN
    of its start: it is not started again a second time, the ticket asks which session is next."""
    began = started.get("began")
    return bool(started.get("again") and began and not started.get("bootEnded")
                and prwatch.parse_stamp(chosen["ended"]["at"]) - prwatch.parse_stamp(began) < AGAIN_WITHIN)


def newer(config, repo_name, number, review, started, since):
    """True when the PR has work the ended session (`started`: its record in bin/devstart.py) did not take: a finding,
    comment or failing check not among the ids it was started with and not told to it, or a change handed at or after
    `since` (the time it ended). The maintainer, 2026-10-20: a fix session that ended starts again by itself when new
    work comes in, with Fully automatic on."""
    taken, told = set(started.get("ids") or []), (thread.of(config["state_dir"], repo_name, number).get("told") or {})
    ids = open_ids(config, repo_name, number, review) + checks(config, repo_name, number) \
        + teamcomments.pending(config["state_dir"], repo_name, number)
    waiting = [label for label, at in teamcomments.waiting(config["state_dir"], repo_name, number).items()
               if at >= since]
    return any(one not in taken and one not in told for one in ids) or bool(waiting) or any(
        not change.get("done") and change.get("at", "") >= since
        for change in handed.of(config["state_dir"], repo_name, number).values())


def checks(config, repo_name, number):
    """The PR's failing checks your side owes or has still to be given (bin/checksession/checktell.py's resend(), your
    move of a check to a session): a PR's own fix session starts for them alone too (bin/fixsession.py), as the
    ticket's session it replaces was told them."""
    entry = thread.of(config["state_dir"], repo_name, number)
    waiting = {one for message in thread.due(entry, thread.YOU)[0] if message.get("kind") == thread.CHECK
               for one in message.get("ids") or []}
    return sorted(waiting | {one for one in thread.owed(entry) if thread.is_check(one)})


def stands(config, repo_name, number, own, claimed, now):
    """True while the start `claimed` (bin/devstart.py's record) is still wanted as it launches; own: the ticket's
    record now. Nobody on the ticket, or its session gone; or the session it takes the PR from still owes an answer and
    no session was claimed or given the ticket since."""
    if not own.get("session") or own.get("ended"):
        return True
    return claimed.get("because") == QUIET and own.get("at", "") <= claimed.get("at", "") \
        and owes(config, repo_name, number, own, now)


def instead(config, repo_name, number, ids):
    """True when your session's silence on these items goes to PR Watch's own session at WAIT, not to a reminder
    (bin/answerclock.py): the PR's Auto-fix on and work open, no session Auto-fix started on its ticket or running for
    it, and the takeover counts each of them (counted())."""
    import devstart                                       # here: it imports this module
    if not myprs.auto_fix_on(config, repo_name, number):
        return False
    review = selfreview.read(config, repo_name, number)
    own, started = ticketsession.current(config, repo_name, number) or {}, \
        devstart.of_ticket(config, repo_name, number, review)
    if mine(own, started) or health.live(started) is not False:
        return False
    return set(ids) <= set(counted(config, repo_name, number, own)) and bool(work(config, repo_name, number, review))


# ---------- once it runs ----------

def first(repo_name, number, review, branch, ids, labels, push):
    """Its first prompt after the intro: the open findings (`review`: settle.work()'s), the comments that come next,
    and how to answer when there are comments alone, all in the words it may run (devtell.protocol())."""
    said = [devtell.first(repo_name, number, review, branch, True, push=push, fixer=True)] if ids else []
    if labels:
        said.append(COMMENTS.format(labels=", ".join(labels)))
    if not ids:
        said.append(devtell.protocol(repo_name, number, fixer=True))
    return "\n\n".join(said)


def handover(config, ticket, row, because, now):
    """At the launch of a session Auto-fix started (row: {session, name}): it has the ticket from now on, marked so
    (nothing is told until it is first seen running), in place of any session of yours; for every PR of the ticket in
    its repo with Auto-fix on, the failing checks still owed and the teammates' comments that wait for a word go to it
    again (its first prompt has the findings of its own PR; the carry tells the others theirs). A step that breaks is a
    warning: the session runs."""
    try:
        ticketsession.claim(config, ticket, row, f"PR Watch's own session: {because}", now, by=ticketsession.STARTED)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{ticket}: {row['name']} did not take the ticket: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])
    for repo_name, number, _ in prs_of(config, ticket):
        try:
            owed = [one for one in thread.owed(thread.of(config["state_dir"], repo_name, number))
                    if thread.is_check(one)]
            if owed:
                checktell.resend(config, repo_name, number, owed, now)
            teamcomments.retell(config["state_dir"], repo_name, number,
                                teamcomments.waiting(config["state_dir"], repo_name, number))
        except Exception as failure:
            prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: what {row['name']} was to be told again did not "
                           f"go: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                           state_dir=config["state_dir"], repo=repo_name)


def prs_of(config, ticket):
    """[(repo, PR, its private review)] of the ticket's PRs with Auto-fix on (ticket: of_pr()'s key, in one repo)."""
    found = []
    for key in sorted(myprs.auto_fixes(config)):
        repo_name, number = thread.pr_of(key)
        review = selfreview.read(config, repo_name, number) if repo_name else None
        if review and ticketsession.of_pr(config, repo_name, number, review)["key"] == ticket:
            found.append((repo_name, number, review))
    return found


def fixing(config, repo_name, number):
    """The record (bin/devstart.py's) of the session Auto-fix started while it has the PR's ticket and runs, else
    None (a session of yours has it, or nobody)."""
    import devstart                                       # here: it imports this module
    if not any(health.live(kept) is not False for kept in devstart.read(config).values()):
        return None                                       # none runs: no ticket to look up
    started = devstart.of_ticket(config, repo_name, number, selfreview.read(config, repo_name, number) or {})
    own = ticketsession.current(config, repo_name, number) or {}
    return started if health.live(started) is not False and mine(own, started) else None


def refusal(config, repo_name, number, session):
    """What a session is told when it claims or answers for a PR whose ticket a session Auto-fix started has, and it is
    not that one: it is taken. The one Auto-fix started, once you gave the ticket to a session of yours on the card,
    is told it no longer has it (GIVEN). None when it may."""
    import devstart                                       # here: it imports this module
    review = selfreview.read(config, repo_name, number) or {}
    own = ticketsession.current(config, repo_name, number) or {}
    started = devstart.of_ticket(config, repo_name, number, review)
    if given_back(own, started) and started.get("session") == session:
        return GIVEN.format(label=started.get("ticket") or f"{repo_name} #{int(number)}",
                            name=own.get("name") or devtell.UNNAMED)
    if not mine(own, started) or own.get("session") == session:
        return None
    return TAKEN.format(repo=repo_name, pr=int(number), why=started.get("said") or NOBODY,
                        branch=review.get("branch") or "its branch")


def given_back(own, started):
    """True when the session Auto-fix started (`started`: its record in bin/devstart.py) still runs and the ticket's
    record `own` names a session of yours given it on the card, or one that claimed it since (a claim over a session
    Auto-fix started is refused before that: refusal())."""
    return health.live(started) is not False and own.get("claimed") in GAVE \
        and bool(own.get("session")) and own.get("session") != started.get("session")
