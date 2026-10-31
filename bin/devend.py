#!/usr/bin/python3
"""How a session Auto-fix started ends (bin/devstart.py starts it; the turn runs due()).

- Its Claude Code ended, or its window closed (ended()): said once (actions.log). One that ended within QUICK of its
  start, before the ticket kept any session (bin/ticketsession.py) or before it was first seen holding the ticket
  (bin/takeover.py), is a failed start, with how it ended: the findings it carried are untold, the ticket keeps no
  session of it (else the card would ask which is next instead), and its call is notified. Its window, kept for its
  last screen, closes, and the worktrees it was given after its launch are no longer its (bin/devcheckouts.py); its
  worktree goes when its PR is gone. Nothing starts again by itself, unless its work was done: then it ends as below.
- Its work is done (done()) once no PR of the ticket with Auto-fix on has anything left for it (left(): findings or
  comments open, staged work Auto-push is to have it push, a reply to post, a failing check told to it that it did
  not say is not its): its push seen (bin/pushseen.py keeps whose it was), its PR merged or closed, or the rest
  settled with nothing to push (agreed, or gone to you after 3 rounds). Or you gave the ticket to a session of yours
  on the card (takeover.given_back()): it is told once (the door, reviews.tell) that it no longer has it, and its claims and
  answers are refused from then on (takeover.refusal()). Its window then closes at the turn once its session is idle
  (Claude Code's list), or WAIT after it was done, idle or not (one that never goes idle). Its worktree stays while
  the PR is open (a next start takes it up, staged work and all). Its record goes, and the ticket's too while it
  still names it, and PR Watch never picks it for the ticket's PRs again (the turn's list still shows it): the next
  finding or comment starts a session again; said once (actions.log). Work that comes before it closes makes it not
  done again, unless you gave the ticket away. A PR's own fix session (bin/fixsession.py) runs until its PR is merged
  or closed (or you give the PR away); each push of it is told in one line to its story's implementing session.

Why: the maintainer (2026-10-09), on PR Watch's own session fixing and pushing a PR when no session of yours answers:
its end "once the push is seen and the replies posted, or once you give the PR back on the card" (WORK.md, part 4).
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import boot, tmux  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import fixsession  # noqa: E402
import devtell  # noqa: E402
import owners  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import ticketsession  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

QUICK = timedelta(minutes=2)                           # a session that ends this soon after its start failed
WAIT = timedelta(minutes=10)                           # a session done that never goes idle closes then
PUSHED = "its push is seen and its replies are posted"   # why it is done, in actions.log
GONE = "its PR is merged or closed"
SETTLED = "nothing is left for it"
BACK = "you gave {label} to {name}"


def due(config, now, found):
    """The turn's ends: the windows that ended, then the sessions done. found(): Claude Code's session list (None: no
    list on this Mac). Returns what to log."""
    return ended(config, now) + finished(config, now, found)


# ---------- its window ended ----------

def ended(config, now):
    """Each started session whose Claude Code ended or whose window is gone, as the module says. Returns what to
    log."""
    said = []
    for ticket, kept in devstart.read(config).items():
        if kept.get("state") != "started":
            continue
        how = tmux.ended(kept["tmux"])
        if not how:
            continue
        if kept.get("done"):                              # its work was done: it ends as one closed then
            said.append(close(config, ticket, kept, f"{kept['done']['why']} ({how})", now))
            continue
        let_go(config, kept)
        own = ticketsession.read(config).get(ticket) or {}       # no session kept: it was never seen running
        quick = now < prwatch.parse_stamp(kept["at"]) + QUICK or not own.get("session") or own["session"] == \
            kept["session"] and own.get("claimed") == ticketsession.STARTED and not own.get("pid")   # never seen
        if kept.get("gone"):
            devstart.change(config, ticket, None)
        elif quick:
            devstart.untell(config, *thread.pr_of(kept["pr"]), kept["session"], kept.get("ids") or [])
            if own.get("session") == kept["session"]:
                ticketsession.change(config, ticket, None)
            devstart.failed(config, ticket, kept["pr"], kept["ticket"], f"its session ended at once ({how})", now,
                            *thread.pr_of(kept["pr"]))
        else:
            devstart.change(config, ticket, dict(kept, state="ended", at=devstart.stamp(now), began=kept["at"], why=how,
                                                      bootEnded=boot.between(prwatch.parse_stamp(kept["at"]))))
        said.append(f"{kept['pr']}: the session Auto-fix started for {kept['ticket']} ended ({how})")
    return said


def let_go(config, kept):
    """Its window closes and what it was given after its launch goes; its worktree too once its PR is gone."""
    tmux.kill(kept["tmux"])
    devhands.drop_grants(config, kept["session"])
    if kept.get("gone"):
        devhands.drop_worktree(config, *thread.pr_of(kept["pr"]))


# ---------- its work done ----------

def finished(config, now, found):
    """Each running session Auto-fix started that is done closes once idle, or WAIT after it was done. Returns what to
    log."""
    said, listed = [], None
    for ticket, kept in devstart.read(config).items():
        if health.live(kept) is False:
            continue
        if kept.get("fix") and fixsession.due(config, kept):   # the story's implementing session hears its push
            kept = dict(kept, toldPush=fixsession.push_of(config, kept)["sha"])
            devstart.change(config, ticket, kept)
            said.append(f"{kept['pr']}: {kept.get('name')} pushed; {kept.get('story')}'s session is told")
        mark = done(config, ticket, kept, now)
        if not mark:
            continue
        listed = found() if listed is None else listed
        if busy(kept, listed) and now < prwatch.parse_stamp(mark["at"]) + WAIT:
            continue
        said.append(close(config, ticket, kept, mark["why"], now))
    return said


def done(config, ticket, kept, now):
    """{"why", "at"}: why the session is done and since when, else None. The first time, its record keeps it, and one
    you gave the ticket away from is told so in its window; a mark that no longer stands goes."""
    own = ticketsession.read(config).get(ticket) or {}
    given, prs = takeover.given_back(own, kept), takeover.prs_of(config, ticket)
    if given:
        why = BACK.format(label=kept.get("ticket"), name=own.get("name") or devtell.UNNAMED)
    elif kept.get("fix"):                                 # a PR's own fix session: it runs until its PR is gone
        why = GONE if kept.get("gone") else ""
    elif left(config, prs):
        why = ""
    else:                                                 # a push seen stays seen: its PR may be merged by now
        why = (kept.get("done") or {}).get("why") or (PUSHED if pushed(config, prs, kept) else GONE if kept.get(
            "gone") else SETTLED)
    if not why:
        if kept.get("done"):
            devstart.change(config, ticket, {key: value for key, value in kept.items() if key != "done"})
        return None
    if (kept.get("done") or {}).get("why") == why:
        return kept["done"]
    mark = {"why": why, "at": devstart.stamp(now)}
    devstart.change(config, ticket, dict(kept, done=mark))
    if given:
        repo_name, number = thread.pr_of(kept["pr"])
        # Typed since 0af2fe3e4 (2026-10-12), before the door chose by state: it still types for a session with no socket.
        reviews.tell(config, {"name": kept.get("name"), "session": kept.get("session"), "where": kept.get("where"),
                              "tmux": kept.get("tmux"), "key": kept.get("pr"), "what": "the ticket given back"},
                     takeover.refusal(config, repo_name, number, kept["session"]) or why)
    return mark


def free_place(config, now, listed):
    """Ends one started session that is idle with nothing left (not in the middle of a step, left() false), so a
    start that found every place taken (bin/devstart.py AT_ONCE) can go on; its worktree stays, as close() leaves it.
    True when one ended. listed: Claude Code's session list."""
    for ticket, kept in sorted(devstart.read(config).items()):
        if health.live(kept) is not False and not busy(kept, listed) \
                and not left(config, takeover.prs_of(config, ticket)):
            close(config, ticket, kept, SETTLED, now)
            return True
    return False


def left(config, prs):
    """True while a PR of the ticket with Auto-fix on ([(repo, PR, its private review)]) has something left for the
    session: its findings or comments open (takeover.work()), staged work to push, a reply to post, or a failing check
    told to it."""
    for repo_name, number, review in prs:
        if takeover.work(config, repo_name, number, review) or teamcomments.replies(config["state_dir"], repo_name,
                                                                                     number) \
                or staged(config, repo_name, number, review) or checks_told(config, repo_name, number):
            return True
    return False


def staged(config, repo_name, number, review):
    """True while Auto-push is to have the session push work of the PR: a finding fixed locally, or a teammate's
    comment it said fixed at the head, not pushed yet. With Auto-push off nobody pushes it: it waits in the worktree."""
    import pushfixes                                      # here: it imports needsyou, which reads bin/devstart.py
    if not pushfixes.active(config, repo_name, number):
        return False
    return any(item.get("mark") == selfreview.LOCALLY for item in review.get("findings") or []) \
        or bool(teamcomments.flow(config["state_dir"], repo_name, number, review.get("head"))["fixed"])


def checks_told(config, repo_name, number):
    """True while a check told to the session fails now and it did not say it is not its (an ack is still work)."""
    entry = thread.of(config["state_dir"], repo_name, number)
    said = thread.answers_of(entry)
    told = {one for one in entry.get("told") or {} if thread.is_check(one)
            and (said.get(one) or {}).get("word") != thread.NOT_MINE}
    return bool(told and told & owners.open_now(config, repo_name, number))


def pushed(config, prs, kept):
    """True when a push the session made was seen on one of these PRs."""
    return any((fixpush.of(config["state_dir"], repo_name, number).get("pushed") or {}).get("own") == kept["session"]
               for repo_name, number, _ in prs)


def busy(kept, listed):
    """True while the session is in the middle of a step (Claude Code's list; no list: it may be)."""
    if listed is None:
        return True
    row = next((one for one in listed if one.get("session") == kept["session"]), None)
    return bool(row and row.get("busy"))


def close(config, ticket, kept, why, now):
    """let_go(), its record with the ticket's while that names it, and PR Watch never picks it for the ticket's PRs
    again (the turn's session list still has it). Returns what to log."""
    let_go(config, kept)
    devstart.change(config, ticket, None)
    if (ticketsession.read(config).get(ticket) or {}).get("session") == kept["session"]:
        ticketsession.change(config, ticket, None)
    target = {"session": kept["session"], "name": kept.get("name")}
    for repo_name, number in {thread.pr_of(kept["pr"]), *((one, pr) for one, pr, _ in takeover.prs_of(config, ticket))}:
        devtell.refuse(config, repo_name, number, target, now, why, [], "unclaimed")
    return f"{kept['pr']}: the session Auto-fix started for {kept['ticket']} ended: {why}"


class DevTop:
    """What the end of a session no record knows takes from the top (bin/devsession/top.py): each part goes through its
    module at call time, so a test's patch reaches it."""

    def starts(self, config):
        return devstart.read(config)

    def close(self, config, ticket, kept, why, now):
        return close(config, ticket, kept, why, now)

    def watched(self, config, repo_name):
        return devhands.watched(config, repo_name)

    def state(self, repo, number):
        import closedpr
        return closedpr.state(repo, number)


DEV_TOP = DevTop()
