#!/usr/bin/python3
"""Your Claude sessions, from Claude Code's own session list (bin/health/): the repo and branch of each one's
folder, how recent its discussion is and its latest request; never one pr-watch started (its reviews run on its own
tmux server; its messenger and the queue runner's builds are headless). Which one is told about a PR is its ticket's
own (bin/ticketsession.py, bin/devtell.py); those in the repo on another branch are named on the card (elsewhere()),
and the session's name's menu on the card lists yours in a clone of the repo, the ticket's first (switchable()).

Read only: one git call for a folder's origin and one for its branch, kept LOOK_FOR s (the page reads every card).
"""
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
from core import clock, git  # noqa: E402
from core import sessionfile  # noqa: E402

LOOK_FOR = 15                                          # s a folder's repo and branch are kept
TAIL = 262144                                          # bytes of a session's log read for its latest request
places = {}                                            # {folder: (when, (repo short name, branch))}
REQUESTS = {}                                          # {log path: ((size, mtime), its latest request)}


def branch_of(folder):
    """The branch checked out in `folder`, or "" (detached, or not a clone)."""
    try:
        found = subprocess.run(["git", "-C", folder, "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True,
                               text=True, timeout=5)
    except (OSError, subprocess.SubprocessError):
        return ""
    name = found.stdout.strip() if found.returncode == 0 else ""
    return "" if name == "HEAD" else name


def place(config, folder):
    """(the watched repo's short name, its branch) of a folder, or (None, "")."""
    kept = places.get(folder)
    if kept and time.monotonic() < kept[0] + LOOK_FOR:
        return kept[1]
    repo = git.session_repo(dict(config, session_list=True), folder)   # whatever the hook's switch says
    found = (repo["name"], branch_of(folder)) if repo else (None, "")
    places[folder] = (time.monotonic(), found)
    return found


def recent(one):
    """When a session last spoke, in seconds: its log written last, else its last busy or idle."""
    path = health.transcript(one["session"])
    try:
        return os.path.getmtime(path) if path else clock.parse_stamp(one["since"]).timestamp()
    except (OSError, TypeError, ValueError):
        return 0.0


def row(one):
    """A session as the telling takes it: {session, name, pid, cwd, busy, since, messaging, socket, tmux, by_pr_watch,
    apart}."""
    return {key: one.get(key) for key in ("session", "name", "pid", "cwd", "busy", "since", "messaging", "socket",
                                          "tmux", "by_pr_watch", "apart")}


def by_id(found):
    """{session id: the row of its newest process} of every session that runs, PR Watch's own fix and dev sessions
    ("pr-watch+" windows) too: a message goes to that process's socket, and a session counts as ended only when
    none runs it."""
    return {one["session"]: health.newest(one["session"], found) for one in running(found)}


def elsewhere(config, repo_name, branch, found, look=None):
    """[{name, branch}] of the sessions in a clone of the repo on another branch than `branch`, the most recent
    discussion first: the card's note next to Auto-fix names them, so a busy repo does not read as the PR's session."""
    if not branch:
        return []
    look, there = look or (lambda folder: place(config, folder)), []
    for one in yours(found):
        repo, at = look(one["cwd"])
        if repo == repo_name and at != branch:
            there.append(dict(one, branch=at))
    return [{"session": one["session"], "name": health.label(one),
             "branch": one["branch"] or "no branch"} for one in sorted(there, key=recent, reverse=True)]


def switchable(config, repo_name, found, taken, look=None):
    """The sessions the session's name's menu lists: yours (yours()) in a clone of the repo, never one pr-watch started
    for its own work (by_pr_watch), those in `taken` (the ticket's) first in their order, then the most recent
    discussion first. look(folder) gives (repo short name, branch), place() by default."""
    look = look or (lambda folder: place(config, folder))
    first = {one["session"]: at for at, one in enumerate(taken)}
    here = [one for one in yours(found) if not one.get("by_pr_watch") and look(one["cwd"])[0] == repo_name]
    return sorted(here, key=lambda one: (first.get(one["session"], len(first)), -recent(one)))


def running(found):
    """The sessions of the list that run, each with its folder, never a headless build. found: health.sessions(), or
    None."""
    return [one for one in found or [] if not one.get("headless") and one.get("session") and one.get("cwd")]


def yours(found):
    """The sessions of the list a person runs: never one pr-watch started (its reviews, its messenger, the runner's
    headless builds), each with its folder. found: health.sessions(), or None."""
    return [one for one in running(found) if not one.get("by_pr_watch")]


def prompt_text(entry):
    """The text a person typed, from one line of a session's log, or ""."""
    text = sessionfile.typed(entry) if entry.get("type") == "user" else ""
    return "" if text.startswith("<") else text      # a command's or the harness's own lines


def asked(session):
    """The first line of the latest request typed into a session (its log's last prompt), or "". Read again only when
    its log changed: every card's telling line asks it of each of your sessions."""
    path = health.transcript(session) if session else None
    return sessionfile.per_change(REQUESTS, path, latest_request, "")


def latest_request(path):
    """asked() of the log at `path`, read now."""
    for entry in reversed(sessionfile.tail(path, TAIL, (b'"user"',))):
        text = prompt_text(entry)
        if text:
            return text.splitlines()[0][:160]
    return ""
