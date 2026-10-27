#!/usr/bin/python3
"""One dev session per ticket and repo: every PR of a ticket in a repo tells the same Claude session, chosen once
(bin/devtell.py tells it); a story with PRs in several repos has one session per repo (bin/devsession/tiekey.py). The PR's ticket
is the story of the key it names (its review's, else its branch's or title's: bin/cards/ticketkey.py; a subtask's story:
bin/tickets/ticketroot.py); a PR that names none is its own ticket ("<repo>#<PR>"). The ticket's sessions: yours that run on
the PR's branch, on a branch of the ticket (a key in it whose story is the ticket), or whose name carries the ticket's
key, its story's label (bin/tickets/ticketlabels.py) or the PR's own key; the most recent discussion first
(bin/devsession/devsession.py). One named for another story is none of them. The first one seen, one in a clone of the PR's repo
before the others, then one named for the ticket, becomes the ticket's session in that repo and keeps it, also on
another branch, until you pick another (Change session on a card); another on the ticket gets nothing. The first choice
after an update keeps the session the PR told before. While Jira is asked for a subtask's story nobody is chosen; a
choice kept under the subtask's own key (its story was not known then) moves to the story. A session that gets a new
id in the same process (/clear) stays the ticket's. When it ends, PR Watch says so once (actions.log) and every card
of the ticket asks which one is told next; nothing is told meanwhile. One that comes back is the ticket's again.
While the story builds by itself (bin/fixsession.py), each PR of it is a ticket of its own ("<repo>#<PR>", "fix"):
none of your sessions is picked for it, not even the story's implementing one, and a prompt on its branch hears
nothing; only the fix session Auto-fix starts for it, or one you give it on the card, is its session. The name table
(bin/sessions/, bin/fixname.py) decides which window is the PR's: one named for another PR is dropped.

A session claims a PR with `pr-watch-ctl.sh claim <repo> <pr>` (bin/claims.py), or you give it one on the card (the
session's name's menu, "Give #N to it"): either ties the ticket in that repo to it, and PR Watch's own pick ("the first
on it") only proposes until then: the card says "picked by PR Watch". A pick never replaces a claim; a claim replaces
anything. A session that let the PR go (unclaim) or said "not mine" for it (bin/answers.py) is never picked for it
again; a pick of one named for another story is dropped at the next send, and the ticket chooses again; so is a pick
outside the PR's repo once one in a clone of it is on the ticket.

Kept in <state_dir>/ticketsessions.json: {ticket in a repo (bin/devsession/tiekey.py): {"session", "name", "pid", "at", "why",
"claimed": "session" (it ran claim), "card" (you gave it) or "start" (a session Auto-fix started has it from its launch:
bin/takeover.py; until it is first seen running, nobody is told and it is not seen gone), "ended": when it was seen
gone}}; name and pid follow the session's newest process (a rename, a resume: follow()). While one Auto-fix started has
the ticket, another's claim is refused: it is taken.

Why: the maintainer (2026-10-07), on a card where two sessions on the branch stood as round buttons and one click
changed which got the findings: "this is error prone", then "one dev session per ticket". Per repo: bin/devsession/tiekey.py.
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from devsession.api import devsession  # noqa: E402
import devtell  # noqa: E402
import fixname  # noqa: E402
import fixsession  # noqa: E402
from devsession.api import ticketnames  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from cards.api import ticketkey  # noqa: E402
from tickets.api import ticketroot  # noqa: E402
from devsession.api import tiekey  # noqa: E402
from core import clock, files  # noqa: E402
from tickets import api as tickets  # noqa: E402
from thread import api as thread  # noqa: E402

FILE = "ticketsessions.json"                           # in the state folder
RESTART_WAIT = timedelta(minutes=5)                    # a restarted session is listed again within this, else it ended
STARTED = "start"                                      # "claimed": a session Auto-fix started has it (bin/takeover.py)


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return tiekey.read(path(config))


def change(config, key, value):
    """One ticket's record replaced by `value` (None: none), under its file's lock."""
    tiekey.put(path(config), key, value)


def drop(config, keys):
    """The sessions of PRs with no ticket, merged or closed ("<repo>#<PR>"), go; a ticket's stays for its next PR."""
    files.drop_keys(path(config), keys)


# ---------- which ticket ----------

def of_pr(config, repo_name, number, review, now=None):
    """{key: what the session is kept under, the ticket in the PR's repo (bin/devsession/tiekey.py; None while Jira is asked for
    the story), ticket: the story shown on the card or None, keys: the keys that name it, repo: the PR's; own: the
    PR's own key and fix: True while the story builds by itself (bin/fixsession.py: the PR is kept under its own
    "<repo>#<PR>")} of a PR, from its private review (review: selfreview.read()), at `now` (the clock's when not
    given)."""
    review = review or {}
    named = ticketkey.find(review.get("branch"), review.get("title"), None, config.get("jira_team"))
    own = review.get("ticket") or (named[0] if named else None)
    if not own:
        return {"key": thread.key_of(repo_name, number), "ticket": None, "keys": set(), "repo": repo_name}
    story = ticketroot.story(config, own, now)
    if story and fixsession.automatic(config, story):
        return {"key": thread.key_of(repo_name, number), "ticket": story, "keys": {story, own}, "repo": repo_name,
                "own": own, "fix": True}
    return {"key": story and tiekey.of(story, repo_name), "ticket": story or own, "keys": {story or own, own},
            "repo": repo_name}


def placed(one, look):
    """A session's row (devsession.row()) with the repo its folder is a clone of ("repo": None when none watched) and
    the branch checked out there ("branch": "" when none): a session told about another repo's PR is no place to read
    that PR's fixes, and one on another branch is told to fix the PR in a worktree (bin/devintro.py)."""
    repo, branch = look(one["cwd"])
    return dict(devsession.row(one), repo=repo, branch=branch)


def on_ticket(config, ticket, repo_name, branch, found, look):
    """Rows (placed()) of your sessions on the ticket, the most recent discussion first: on the PR's branch, on a
    branch of the ticket, or whose name carries its key or label; never one named for another story; none for a PR of
    a story that builds by itself (its fix session is started for it). found: health.sessions(); look(folder): (repo
    short name, branch)."""
    if ticket.get("fix"):
        return []
    def there(one):
        if ticketnames.for_another(config, ticket, one.get("name")):
            return False
        repo, at = look(one["cwd"])
        return bool(branch) and (repo, at) == (repo_name, branch) \
            or ticketnames.names_it(config, ticket, "branch", at) \
            or ticketnames.names_it(config, ticket, "title", one.get("name"))
    return [placed(one, look) for one in sorted(filter(there, devsession.yours(found)), key=devsession.recent,
                                                reverse=True)]


# ---------- its session ----------

def kept_for(config, ticket):
    """The ticket's record in the PR's repo, or None. One kept under the PR's own key while its story was not known
    moves to the story; one kept per story before that names no repo moves to the repo of its session's folder."""
    data = read(config)
    if data.get(ticket["key"]) or ticket.get("fix"):     # a PR's own: never the story's record
        return data.get(ticket["key"])
    moved = tiekey.taken_over(config, data, ticket)
    if not moved:
        return None
    change(config, ticket["key"], data[moved])
    change(config, moved, None)
    return data[moved]


def claim(config, key, row, why, now, by=None):
    """The ticket's session is `row` from now on; by: "session" or "card" for a claim, None for PR Watch's pick."""
    name = row.get("name") or "an unnamed session"
    change(config, key, {"session": row["session"], "name": name, "pid": row.get("pid"),
                         "at": now.strftime(prwatch.STAMP), "why": why, **({"claimed": by} if by else {})})
    prwatch.log_action(config["state_dir"], f"{key}: {name} is its dev session ({why})")


def restarting(config, session, now):
    """PR Watch restarts `session` (bin/claudeupdate.py): its record, whichever ticket holds it, waits for the new
    process (pid cleared, "restarting" set) instead of calling it gone; chosen() follows it once listed."""
    for key, kept in read(config).items():
        if isinstance(kept, dict) and kept.get("session") == session:
            change(config, key, {**{name: value for name, value in kept.items() if name != "pid"},
                                 "restarting": now.strftime(prwatch.STAMP)})


def restart_pending(kept, now):
    """True while the session of `kept` was restarted (restarting()) not long ago and is not listed yet."""
    try:
        return now < clock.parse_stamp(kept["restarting"]) + RESTART_WAIT
    except (KeyError, TypeError, ValueError):
        return False


def ended(config, key, kept, now):
    """The ticket's session is gone: said once (actions.log), and kept as ended until you pick another."""
    if kept.get("ended"):
        return kept
    kept = dict(kept, ended=now.strftime(prwatch.STAMP))
    change(config, key, kept)
    prwatch.log_action(config["state_dir"], f"{key}: its dev session {kept['name']} ended; its PRs' cards ask which "
                                            "session is told next, and nothing is told meanwhile")
    return kept


def follow(config, key, kept, row):
    """The ticket's record takes the name and process its session runs under now (a rename, a resume): the card and
    what PR Watch says name it as Claude Code's list does. Returns the record."""
    name = row.get("name") or "an unnamed session"
    if (kept.get("name"), kept.get("pid")) == (name, row.get("pid")):
        return kept
    if kept.get("name") != name:
        prwatch.log_action(config["state_dir"], f"{key}: its dev session {kept.get('name')} is named {name} now")
    kept = dict(kept, name=name, pid=row.get("pid"))
    change(config, key, kept)
    return kept


def unless_another(config, ticket, kept, name):
    """The ticket's record, or None once it is dropped: PR Watch's own pick of a session named for another story
    (ticketnames.for_another(), `name` its name now) goes, and the ticket chooses again. A claim, or one you gave it
    on the card, stays: that was a word, not a guess."""
    if not kept or kept.get("claimed") or not ticketnames.for_another(config, ticket, name):
        return kept
    return dropped(config, ticket["key"], name, "is named for another story")


def unless_elsewhere(config, ticket, kept, running, there, look):
    """The ticket's record, or None once it is dropped: PR Watch's own pick of a session whose folder is not a clone of
    the PR's repo goes once one in a clone of it may be picked (there: proposed()), and the ticket chooses again. A
    claim, or one you gave it on the card, stays."""
    one = running.get(kept.get("session")) or {}
    if kept.get("claimed") or not one.get("cwd") or look(one["cwd"])[0] == ticket["repo"] \
            or not any(other["repo"] == ticket["repo"] for other in there):
        return kept
    return dropped(config, ticket["key"], one.get("name"), f"works outside {ticket['repo']}")


def dropped(config, key, name, why):
    """PR Watch's pick of the session `name` goes, said once (actions.log): None."""
    change(config, key, None)
    prwatch.log_action(config["state_dir"], f"{key}: {name} {why}, so it is no longer its dev session; PR Watch "
                                            "chooses again")
    return None


def same_process(kept, running):
    """The running session in the kept one's process under a new id (/clear starts one), or None."""
    return next((one for one in running.values() if kept.get("pid") and one.get("pid") == kept["pid"]), None)


def first(config, ticket, repo_name, number, there):
    """The session the ticket gets first in the PR's repo: of those in a clone of it, else of all on it; of those
    named for it (its story's label, its key or the PR's own), else of all; the one this PR told before (its telling
    from before one session per ticket, or its old pick on the card), else the most recent discussion."""
    there = [one for one in there if one.get("repo") == repo_name] or there
    there = ticketnames.named_for_it(config, ticket, there) or there
    tell = devtell.of(config, repo_name, number)
    before = [tell.get("pick"), (tell.get("told") or {}).get("session")]
    return next((one for session in before for one in there if session and one["session"] == session), there[0])


def proposed(config, repo_name, number, there):
    """The ticket's sessions PR Watch may pick for this PR: not one that let it go or said it is not its."""
    gone = set(devtell.of(config, repo_name, number).get("refused") or {})
    return [one for one in there if one["session"] not in gone]


def chosen(config, repo_name, number, review, found, look=None, now=None):
    """{ticket: the story or None, sessions: the ticket's sessions, its own first, ended: {name, at} while its own is
    gone (then none of `sessions` is told), else None, claimed: {by, at} when its own claimed it or you gave it, None
    for PR Watch's pick, near: those on the ticket while every one of them said no to the PR, fix: True when the PR is
    a story's that builds by itself (of_pr())}. The first one seen (not
    one that said no to the PR) becomes the ticket's own. found: health.sessions() (None: no list on this Mac,
    nothing is chosen); look(folder): (repo short name, branch), devsession.place() when not given."""
    now = now or prwatch.clock()
    ticket = of_pr(config, repo_name, number, review, now)
    look = look or (lambda folder: devsession.place(config, folder))
    shown = {"ticket": ticket["ticket"], "sessions": [], "ended": None, "claimed": None, "near": [],
             **({"fix": True} if ticket.get("fix") else {})}
    if found is None or not ticket["key"]:               # no list, or Jira still asked for the story
        return shown
    there = on_ticket(config, ticket, repo_name, (review or {}).get("branch"), found, look)
    kept, running = kept_for(config, ticket), devsession.by_id(found)
    again = same_process(kept, running) if kept and kept.get("session") not in running else None
    if again:
        claim(config, ticket["key"], again, f"{kept['name']} under a new id in the same process", now,
              by=kept.get("claimed"))                     # its claim goes with it
        devtell.moved(config, kept["session"], again["session"])   # and a stop you set on it
        kept = read(config)[ticket["key"]]
    if kept:                                              # a pick named for another story goes: chosen again
        kept = unless_another(config, ticket, kept, (running.get(kept.get("session")) or kept).get("name"))
    if ticket.get("fix"):                                 # a PR's own: the session the name table names for it
        kept = fixname.pick(config, ticket, number, kept, running, now)
    picks = proposed(config, repo_name, number, there)
    if kept:                                              # a pick in another repo goes once one in this one may be
        kept = unless_elsewhere(config, ticket, kept, running, picks, look)
    if kept and kept.get("session") not in running and (restart_pending(kept, now) or (
            kept.get("claimed") == STARTED and not kept.get("pid"))):
        return shown                                      # not listed yet (new, or restarting): nobody is told meanwhile
    if kept and kept.get("session") in running:
        if kept.get("ended"):                             # it came back: the ticket's again
            kept = {key: value for key, value in kept.items() if key != "ended"}
            change(config, ticket["key"], kept)
        kept = follow(config, ticket["key"], {name: value for name, value in kept.items() if name != "restarting"},
                      running[kept["session"]])
        devtell.named(config, repo_name, number, kept["session"], kept["name"])
        own = placed(running[kept["session"]], look)
        claimed = {"by": kept["claimed"], "at": kept["at"]} if kept.get("claimed") else None
        return dict(shown, sessions=[own] + [one for one in there if one["session"] != own["session"]],
                    claimed=claimed)
    if kept:
        kept = ended(config, ticket["key"], kept, now)
        return dict(shown, sessions=there, ended={"name": kept["name"], "at": kept["ended"]})
    if not picks:                                         # those on it said no: the card offers them, tells none
        return dict(shown, near=there)
    own = first(config, ticket, repo_name, number, picks)
    claim(config, ticket["key"], own, f"the first on it, seen for {repo_name} #{number}", now)
    return dict(shown, sessions=[own] + [one for one in there if one is not own])


def told(shown):
    """The rows a run may tell, the ticket's own first; none while it is gone (chosen()'s)."""
    return [] if shown["ended"] else shown["sessions"]


def record(config, ticket):
    """The ticket's record (of_pr()'s ticket), or {} (none, or Jira still asked for its story)."""
    return (read(config).get(ticket["key"]) if ticket["key"] else None) or {}


def live(kept):
    """A ticket's record while its session is not seen gone, else None."""
    return kept if kept.get("session") and not kept.get("ended") else None


def current(config, repo_name, number):
    """The PR's ticket's record while its session is not seen gone, else None."""
    return live(record(config, of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))))


def above(config, repo_name, number, review=None):
    """{session, name} of the session the PR's other sessions answer to: its story's, which a story that builds by
    itself keeps apart from the PR's own fix session (bin/fixsession.py); None while that one is gone or not
    started. A private review's report goes to it and no further. review: the PR's, when given; else its record, else
    what the first review's start printed (it has no record before its pass ends)."""
    review = review or selfreview.read(config, repo_name, number) or \
        files.read_json(selfreview.start_path(config, repo_name, number))
    of = of_pr(config, repo_name, number, review)
    kept = fixsession.story_session(config, of["ticket"]) if of.get("fix") else live(record(config, of))
    return {"session": kept["session"], "name": kept.get("name")} if kept else None


def unseen(config, repo_name, number):
    """True while the PR's ticket's session is one Auto-fix started that was not seen running yet: what goes to your
    side waits for it (bin/threadcarry.py)."""
    kept = current(config, repo_name, number) or {}
    return kept.get("claimed") == STARTED and not kept.get("pid")


def keeps(config, repo_name, number, session):
    """True when `session` is the PR's ticket's own and not seen gone (the turn has nothing to choose)."""
    return bool(session) and (current(config, repo_name, number) or {}).get("session") == session


def hears(config, repo_name, number, review, session, now=None):
    """The hook's way, at a prompt in a session on the PR's branch: True when it is the ticket's own, or the first on
    it (it becomes the ticket's own); another one hears nothing, and so does one named for another story, and any
    while the own one is gone or Jira is still asked for the story."""
    ticket = of_pr(config, repo_name, number, review, now)
    if not ticket["key"]:
        return False
    if session in (devtell.of(config, repo_name, number).get("refused") or {}):
        return False                                      # it let the PR go, or said it is not its
    kept = kept_for(config, ticket)
    kept = unless_another(config, ticket, kept, (kept or {}).get("name"))
    if not kept and ticket.get("fix"):                    # its fix session is started for it: a prompt claims nothing
        return False
    if not kept and session.startswith("pid-"):          # a Claude Code that gives no session id: told, never kept
        return True
    if not kept:
        process = (health.files_of(session) or [{}])[0]
        if ticketnames.for_another(config, ticket, process.get("name")):
            return False                                  # named for another story: never the first on it
        claim(config, ticket["key"], {"session": session, "name": process.get("name"), "pid": process.get("pid")},
              f"the first on it, at its prompt for {repo_name} #{number}", now or prwatch.clock())
        return True
    return kept.get("session") == session and not kept.get("ended")


def switch(config, repo_name, number, session, name=None, found=None, now=None):
    """A session picked in a card's name menu: (ok, message). The session picked becomes the ticket's own for every PR of
    it in the PR's repo; it must be one of yours that runs now."""
    running = devsession.by_id(health.sessions() if found is None else found)
    if session not in running:
        return False, f"{name or 'That session'} no longer runs: pick another"
    ticket = of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))
    if not ticket["key"]:
        return False, f"{ticket['ticket']}'s story is being read from Jira: try again in a minute"
    row = devsession.row(running[session])
    give_to(config, repo_name, number, ticket, row, "card", f"given on {repo_name} #{number}'s card", now)
    about = f"every PR of {ticket['ticket']} in {repo_name} tells it" if ticket["ticket"] and not ticket.get("fix") \
        else "this PR tells it"
    return True, f"{health.label(row, 'That session')} is the session from now on: {about}"


def give_to(config, repo_name, number, ticket, row, by, why, now=None):
    """A claim: the session `row` runs the ticket from now on, over any pick or claim, and takes back what it said no
    to for this PR."""
    claim(config, ticket["key"], row, why, now or prwatch.clock(), by=by)
    devtell.welcome(config, repo_name, number, row["session"])


def take(config, repo_name, number, row, now=None):
    """`pr-watch-ctl.sh claim`: the session `row` ({session, name, pid}) runs the PR's ticket in its repo from now on,
    over PR Watch's pick and over another's claim, but not over a session Auto-fix started (bin/takeover.py): (ok,
    message)."""
    import takeover                                       # here: it imports this module
    ticket = of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))
    if not ticket["key"]:
        return False, f"{ticket['ticket']}'s story is being read from Jira: claim again in a minute"
    taken = takeover.refusal(config, repo_name, number, row["session"])
    if taken:
        return False, taken
    give_to(config, repo_name, number, ticket, row, "session", f"claimed by it for {repo_name} #{number}", now)
    about = f"every PR of {ticket['ticket']} in {repo_name}" if ticket["ticket"] and not ticket.get("fix") \
        else f"{repo_name} #{number}"
    return True, f"{row.get('name') or 'This session'} has claimed {about}: PR Watch tells it, and only it"


def release(config, repo_name, number, session, now=None):
    """`pr-watch-ctl.sh unclaim`: the session lets the PR go; PR Watch never picks it for it again. (ok, message)."""
    ticket = of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))
    kept = record(config, ticket)
    if kept.get("session") != session:
        return False, f"this session has not claimed {repo_name} #{number}: nothing to let go"
    change(config, ticket["key"], None)
    prwatch.log_action(config["state_dir"], f"{ticket['key']}: {kept.get('name')} let {repo_name} #{number} go")
    return True, f"Let {repo_name} #{number} go: its card asks which session takes it"
