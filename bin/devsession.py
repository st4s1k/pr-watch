#!/usr/bin/python3
"""Which Claude session works on a PR's branch: the one pr-watch tells its findings (bin/devtell.py). From Claude
Code's own session list (bin/presence.py): a session that runs now, in a clone of the PR's repo (its git origin) on
the PR's head branch; never one pr-watch started (its reviews run on its own tmux server; its messenger and the queue
runner's builds are headless). Several: the one you picked on the card
first, then the one told already, then the most recent discussion (its log written last, else its last busy or idle).

Read only: one git call for a folder's origin and one for its branch, kept LOOK_FOR s (the page reads every card).
"""
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import presence  # noqa: E402
import prwatch  # noqa: E402
import sessionfile  # noqa: E402

LOOK_FOR = 15                                          # s a folder's repo and branch are kept
TAIL = 262144                                          # bytes of a session's log read for its latest request
places = {}                                            # {folder: (when, (repo short name, branch))}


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
    repo = prwatch.session_repo(dict(config, session_list=True), folder)   # whatever the hook's switch says
    found = (repo["name"], branch_of(folder)) if repo else (None, "")
    places[folder] = (time.monotonic(), found)
    return found


def recent(one):
    """When a session last spoke, in seconds: its log written last, else its last busy or idle."""
    path = presence.transcript(one["session"])
    try:
        return os.path.getmtime(path) if path else prwatch.parse_stamp(one["since"]).timestamp()
    except (OSError, TypeError, ValueError):
        return 0.0


def on_branch(config, repo_name, branch, found, look=None):
    """[{session, name, cwd, busy, since, messaging}] of the sessions on `branch` of the repo, the most recent
    discussion first. found: presence.sessions() (None: no list on this Mac); look(folder): (repo short name,
    branch), place() when not given."""
    if not found or not branch:
        return []
    look = look or (lambda folder: place(config, folder))
    there = [one for one in yours(found) if look(one["cwd"]) == (repo_name, branch)]
    return [{key: one.get(key) for key in ("session", "name", "cwd", "busy", "since", "messaging")}
            for one in sorted(there, key=recent, reverse=True)]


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
    return [{"name": one["name"] or "an unnamed session", "branch": one["branch"] or "no branch"}
            for one in sorted(there, key=recent, reverse=True)]


def yours(found):
    """The sessions of the list a person runs: never one pr-watch started (its reviews, its messenger, the runner's
    headless builds), each with its folder. found: presence.sessions(), or None."""
    return [one for one in found or [] if not one.get("pr_watch") and not one.get("headless") and one.get("session")
            and one.get("cwd")]


def ordered(sessions, *first):
    """The sessions with these first, in this order, while they are among them: the one you picked, then the one told
    (it stays the one told while it is on the branch), then the most recent discussion."""
    rank = {session: at for at, session in enumerate(one for one in first if one)}
    return sorted(sessions, key=lambda one: rank.get(one["session"], len(rank)))


def prompt_text(entry):
    """The text a person typed, from one line of a session's log, or ""."""
    text = sessionfile.typed(entry) if entry.get("type") == "user" else ""
    return "" if text.startswith("<") else text      # a command's or the harness's own lines


def asked(session):
    """The first line of the latest request typed into a session (its log's last prompt), or ""."""
    path = presence.transcript(session) if session else None
    for entry in reversed(sessionfile.tail(path, TAIL, (b'"user"',))):
        text = prompt_text(entry)
        if text:
            return text.splitlines()[0][:160]
    return ""
