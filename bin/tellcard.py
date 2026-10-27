"""The telling on a PR's My PRs card (bin/devtell.py keeps the record): its line, card(), and its presses: Send
(owe()), Stop telling and Tell again (press())."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from myprs import api as myprs  # noqa: E402
from devsession.api import devsession  # noqa: E402
import devtell  # noqa: E402
import prwatch  # noqa: E402
from core import files  # noqa: E402
from health import api as health  # noqa: E402
from sessions import api as names  # noqa: E402
from thread import api as thread  # noqa: E402

PRESSES = {"stop": "Stopped telling {name}: nothing more about this PR goes to it",
           "again": "Telling {name} again: the open findings go first"}
AGAIN_OFF = "Telling {name} again: Auto-fix is off for this PR, so Send to my session tells it"


def owe(config, repo_name, number, ids, paid=False):
    """A Send press on the card: these findings go to the ticket's session (also with Auto-fix off); paid: they
    went (or nobody is there to take them), and leave the list (a press meanwhile keeps its own)."""
    with files.locked(devtell.path(config)):
        data = devtell.read(config)
        kept, given = data.setdefault(thread.key_of(repo_name, number), {}), {str(one) for one in ids}
        owed = set(kept.pop("findings", None) or [])
        owed = owed - given if paid else owed | given
        if owed:
            kept["findings"] = sorted(owed)
        prwatch.write_json(devtell.path(config), data)


def press(config, repo_name, number, do, session, name=None):
    """Stop telling or Tell again on the card: (ok, message)."""
    if do not in PRESSES or not session:
        return False, "which session?"
    changes = {"stop": {"stopped": session, "owed": "stop"},
               "again": {"stopped": None, "owed": None, "told": None}}[do]
    devtell.change(config, repo_name, number, changes)
    name = name or "that session"
    if do == "stop":
        return True, PRESSES["stop"].format(name=name)
    told_again(config, repo_name, number)
    return True, (PRESSES["again"] if myprs.auto_fix_on(config, repo_name, number) else AGAIN_OFF).format(name=name)


def told_again(config, repo_name, number):
    """Tell again: each item its session owes an answer starts its clock over (bin/answerclock.py), so the time it
    was stopped never counts."""
    owed = thread.owed(thread.of(config["state_dir"], repo_name, number))
    thread.told(config["state_dir"], repo_name, number, list(owed), prwatch.clock())


def card(config, repo_name, number, branch, sessions, others=(), waits=0, ticket=None, ended=None, claimed=None,
         menu=()):
    """The card's telling line: {state, number, branch, ticket, name, session, busy, since, asked, told, also, menu,
    ended, waits, others, claimed, refused, tmux}. claimed: {by: "session" | "card", at} when the session claimed the
    PR or you gave it, None when PR Watch picked it (the card says "picked by PR Watch"); refused: what it said when it
    said "not mine" (state "not mine": nothing goes to it, the card asks where the items go). sessions: the ticket's
    that run, its own first (bin/ticketsession.py: chosen()); ticket: the PR's story, None when it names none (one
    session per PR); ended: {name, at} while the ticket's own is gone, then none of `sessions` is told and the line
    asks which one is next (the name's menu: `menu`). state: "off" (the PR's Auto-fix off: nothing by
    itself), "none" (no session on the ticket: "N findings wait for a session ▾", `waits` open findings wait for one, none
    gone to you), "telling", "stopped" (Stop telling; also with Auto-fix off: a Send is refused too), "no messaging"
    (a Claude Code without it: the hook tells it at its next prompt), "not mine", "ended". also: the ticket's other
    sessions, which get nothing, each with its latest request for its hover (asked); others: your sessions in the repo
    on another branch (devsession.elsewhere()); menu: your own sessions in a clone of the repo, the ticket's first
    (devsession.switchable()), the same shape as also, no key when there are none; the name's menu and the owner
    boxes list only these (also Auto-fix's starting line, which "none" becomes: bin/devstart.py; Give #N to it)."""
    tell, auto = devtell.of(config, repo_name, number), myprs.auto_fix_on(config, repo_name, number)
    shown = {"state": "off" if not auto else "none", "number": int(number), "branch": branch or "its branch",
             "ticket": ticket}
    rows = lambda some: [{"session": one["session"], "name": health.label(one, devtell.UNNAMED),   # noqa: E731
                          "busy": one["busy"], "since": one["since"], "asked": devsession.asked(one["session"])}
                         for one in some]
    shown.update({"menu": rows(menu)} if menu else {})   # "none" too: Auto-fix's starting line has the menu
    if ended:
        return dict(shown, state="ended", ended=ended, also=rows(sessions))
    if not sessions:
        return dict(shown, waits=waits, others=list(others)) if auto else shown
    target, told = sessions[0], tell.get("told") or {}
    shown.update(name=health.label(target, devtell.UNNAMED), session=target["session"], busy=target["busy"],
                 since=target["since"], asked=devsession.asked(target["session"]), also=rows(sessions[1:]),
                 told={key: told.get(key) for key in ("at", "what", "status", "notice", "name")}
                 if told.get("session") == target["session"] else None, claimed=claimed,
                 tmux=target.get("tmux") or "", ours=names.ours(target.get("tmux")), refused=devtell.refused(tell, target["session"]), others=list(others))
    if shown["refused"]:
        shown["state"] = "not mine"
    elif devtell.stopped_for(tell, target["session"]):
        shown["state"] = "stopped"
    elif auto:
        shown["state"] = "telling" if target["messaging"] else "no messaging"
    return shown
