#!/usr/bin/python3
"""One dev session per ticket: every PR of a ticket tells the same Claude session, chosen once (bin/devtell.py tells
it). The PR's ticket is the story of the key it names (its review's, else its branch's or title's: bin/ticketkey.py; a
subtask's story: bin/ticketroot.py); a PR that names none is its own ticket ("<repo>#<PR>"). The ticket's sessions:
yours that run on the PR's branch, on a branch of the ticket (a key in it whose story is the ticket), or whose name
carries the ticket's key or the PR's own; the most recent discussion first (bin/devsession.py). The first one seen
becomes the ticket's session and keeps it, also on another branch, until you pick another ("Tell another session…" on
a card); another on the ticket gets nothing. The first choice after an update keeps the session the PR told before.
While Jira is asked for a subtask's story nobody is chosen; a choice kept under the subtask's own key (its story was
not known then) moves to the story. A session that gets a new id in the same process (/clear) stays the ticket's.
When it ends, PR Watch says so once (actions.log) and every card of the ticket asks which one is told next; nothing is
told meanwhile. One that comes back is the ticket's again.

Kept in <state_dir>/ticketsessions.json: {ticket: {"session", "name", "pid", "at", "why", "ended": when it was seen
gone}}.

Why: the maintainer (2026-10-07), on a card where two sessions on the branch stood as round buttons and one click
changed which got the findings: "this is error prone", then "one dev session per ticket".
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devsession  # noqa: E402
import devtell  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketkey  # noqa: E402
import ticketroot  # noqa: E402
from core import files  # noqa: E402
from thread import api as thread  # noqa: E402

FILE = "ticketsessions.json"                           # in the state folder


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return files.read_tables(path(config))


def change(config, key, value):
    """One ticket's record replaced by `value` (None: none), under its file's lock."""
    with files.locked(path(config)):
        data = read(config)
        data.pop(key, None)
        data.update({key: value} if value else {})
        prwatch.write_json(path(config), data)


def drop(config, keys):
    """The sessions of PRs with no ticket, merged or closed ("<repo>#<PR>"), go; a ticket's stays for its next PR."""
    files.drop_keys(path(config), keys)


# ---------- which ticket ----------

def of_pr(config, repo_name, number, review):
    """{key: what the session is kept under (None while Jira is asked for the story), ticket: the story shown on the
    card or None, keys: the keys that name it} of a PR, from its private review (review: selfreview.read())."""
    review = review or {}
    named = ticketkey.find(review.get("branch"), review.get("title"), None, config.get("jira_team"))
    own = review.get("ticket") or (named[0] if named else None)
    if not own:
        return {"key": thread.key_of(repo_name, number), "ticket": None, "keys": set()}
    story = ticketroot.story(config, own)
    return {"key": story, "ticket": story or own, "keys": {story or own, own}}


def names_it(config, ticket, where, text):
    """True when a branch (where "branch") or a session's name (where "title") names the ticket: its own keys, and for
    a branch also a key whose story is the ticket (a name's keys are never asked of Jira: "API-12" is a session)."""
    if not ticket["ticket"]:
        return False
    found = ticketkey.keys(where, text)
    return bool(ticket["keys"] & set(found)) or where == "branch" and any(
        ticketroot.story(config, key) == ticket["ticket"] for key in found)


def placed(one, look):
    """A session's row (devsession.row()) with the repo its folder is a clone of ("repo": None when none watched): a
    session told about another repo's PR is no place to read that PR's fixes."""
    return dict(devsession.row(one), repo=look(one["cwd"])[0])


def on_ticket(config, ticket, repo_name, branch, found, look):
    """Rows (placed()) of your sessions on the ticket, the most recent discussion first: on the PR's branch, on a
    branch of the ticket, or whose name carries its key. found: presence.sessions(); look(folder): (repo short name,
    branch)."""
    def there(one):
        repo, at = look(one["cwd"])
        return bool(branch) and (repo, at) == (repo_name, branch) or names_it(config, ticket, "branch", at) \
            or names_it(config, ticket, "title", one.get("name"))
    return [placed(one, look) for one in sorted(filter(there, devsession.yours(found)), key=devsession.recent,
                                                reverse=True)]


# ---------- its session ----------

def kept_for(config, ticket):
    """The ticket's record, or None. One kept under the PR's own key while its story was not known moves to the
    story."""
    data = read(config)
    if data.get(ticket["key"]):
        return data[ticket["key"]]
    moved = next((key for key in sorted(ticket["keys"] - {ticket["key"]}) if data.get(key)), None)
    if not moved:
        return None
    change(config, ticket["key"], data[moved])
    change(config, moved, None)
    return data[moved]


def claim(config, key, row, why, now):
    name = row.get("name") or "an unnamed session"
    change(config, key, {"session": row["session"], "name": name, "pid": row.get("pid"),
                         "at": now.strftime(prwatch.STAMP), "why": why})
    prwatch.log_action(config["state_dir"], f"{key}: {name} is its dev session ({why})")


def ended(config, key, kept, now):
    """The ticket's session is gone: said once (actions.log), and kept as ended until you pick another."""
    if kept.get("ended"):
        return kept
    kept = dict(kept, ended=now.strftime(prwatch.STAMP))
    change(config, key, kept)
    prwatch.log_action(config["state_dir"], f"{key}: its dev session {kept['name']} ended; its PRs' cards ask which "
                                            "session is told next, and nothing is told meanwhile")
    return kept


def same_process(kept, running):
    """The running session in the kept one's process under a new id (/clear starts one), or None."""
    return next((one for one in running.values() if kept.get("pid") and one.get("pid") == kept["pid"]), None)


def first(config, repo_name, number, there):
    """The session the ticket gets first: the one this PR told before (its telling from before one session per
    ticket, or its old pick on the card) while it is on the ticket, else the most recent discussion."""
    tell = devtell.of(config, repo_name, number)
    before = [tell.get("pick"), (tell.get("told") or {}).get("session")]
    return next((one for session in before for one in there if session and one["session"] == session), there[0])


def chosen(config, repo_name, number, review, found, look=None, now=None):
    """{ticket: the story or None, sessions: the ticket's sessions, its own first, ended: {name, at} while its own is
    gone (then none of `sessions` is told), else None}. The first one seen becomes the ticket's own. found:
    presence.sessions() (None: no list on this Mac, nothing is chosen); look(folder): (repo short name, branch),
    devsession.place() when not given."""
    ticket, now = of_pr(config, repo_name, number, review), now or prwatch.clock()
    look = look or (lambda folder: devsession.place(config, folder))
    shown = {"ticket": ticket["ticket"], "sessions": [], "ended": None}
    if found is None or not ticket["key"]:               # no list, or Jira still asked for the story
        return shown
    there = on_ticket(config, ticket, repo_name, (review or {}).get("branch"), found, look)
    kept, running = kept_for(config, ticket), {one["session"]: one for one in devsession.yours(found)}
    again = same_process(kept, running) if kept and kept.get("session") not in running else None
    if again:
        claim(config, ticket["key"], again, f"{kept['name']} under a new id in the same process", now)
        kept = read(config)[ticket["key"]]
    if kept and kept.get("session") in running:
        if kept.get("ended"):                             # it came back: the ticket's again
            change(config, ticket["key"], {key: value for key, value in kept.items() if key != "ended"})
        own = placed(running[kept["session"]], look)
        return dict(shown, sessions=[own] + [one for one in there if one["session"] != own["session"]])
    if kept:
        kept = ended(config, ticket["key"], kept, now)
        return dict(shown, sessions=there, ended={"name": kept["name"], "at": kept["ended"]})
    if not there:
        return shown
    own = first(config, repo_name, number, there)
    claim(config, ticket["key"], own, f"the first on it, seen for {repo_name} #{number}", now)
    return dict(shown, sessions=[own] + [one for one in there if one is not own])


def told(shown):
    """The rows a run may tell, the ticket's own first; none while it is gone (chosen()'s)."""
    return [] if shown["ended"] else shown["sessions"]


def keeps(config, repo_name, number, session):
    """True when `session` is the PR's ticket's own and not seen gone (the turn has nothing to choose)."""
    ticket = of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))
    kept = (read(config).get(ticket["key"]) if ticket["key"] else None) or {}
    return bool(session) and kept.get("session") == session and not kept.get("ended")


def hears(config, repo_name, number, review, session, now=None):
    """The hook's way, at a prompt in a session on the PR's branch: True when it is the ticket's own, or the first on
    it (it becomes the ticket's own); another one hears nothing, and so does any while the own one is gone or Jira is
    still asked for the story."""
    ticket = of_pr(config, repo_name, number, review)
    if not ticket["key"]:
        return False
    kept = kept_for(config, ticket)
    if not kept and session.startswith("pid-"):          # a Claude Code that gives no session id: told, never kept
        return True
    if not kept:
        process = (presence.files_of(session) or [{}])[0]
        claim(config, ticket["key"], {"session": session, "name": process.get("name"), "pid": process.get("pid")},
              f"the first on it, at its prompt for {repo_name} #{number}", now or prwatch.clock())
        return True
    return kept.get("session") == session and not kept.get("ended")


def switch(config, repo_name, number, session, name=None, found=None, now=None):
    """"Tell another session…" on a card: (ok, message). The session picked becomes the ticket's own for every PR of
    it; it must be one of yours that runs now."""
    running = {one["session"]: one for one in devsession.yours(presence.sessions() if found is None else found)}
    if session not in running:
        return False, f"{name or 'That session'} no longer runs: pick another"
    ticket = of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))
    if not ticket["key"]:
        return False, f"{ticket['ticket']}'s story is being read from Jira: try again in a minute"
    row = devsession.row(running[session])
    claim(config, ticket["key"], row, f"picked on {repo_name} #{number}'s card", now or prwatch.clock())
    about = f"every PR of {ticket['ticket']} tells it" if ticket["ticket"] else "this PR tells it"
    return True, f"{row['name'] or 'That session'} is the session from now on: {about}"
