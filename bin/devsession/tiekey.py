#!/usr/bin/python3
"""The key a ticket's session is kept under: per ticket and repo ("ABC-120 in api"); a PR that names no ticket is a
ticket of its own ("api#199", bin/thread/). A claim, a card's Give #N to it and PR Watch's pick take the story's PRs
in that repo only (bin/ticketsession.py), and Auto-fix starts one session per repo (bin/devstart.py): a story with PRs
in several repos has one session per repo.

A file kept per story before (a key that is a story's alone: "ABC-120") is read with each record under the repo it
names (read()), a start's by its PR ("pr"), a session's by the PR its why names ("claimed by it for api #199"), and
its next change writes it so (put()). One that names no repo (a /clear's "under a new id", Auto-fix's own) stays
under the story's key until a PR of the story in its session's repo asks for it (ours()); one whose session is in no
watched repo's clone, or gone, goes to the first PR of the story that asks.

Why: the maintainer, 2026-10-13, "I think your picks are reasonable" to one session per repo: a session on a story
claimed its PR in one repo, PR Watch moved the story's PRs in two other repos to it too, and it and the session of one
of those repos passed each other's messages back and forth.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from devsession.api import devsession  # noqa: E402
from core import files  # noqa: E402
from health import api as health  # noqa: E402
from thread import api as thread  # noqa: E402

IN = " in "
NAMED = re.compile(r"(\S+) #\d+")                      # the PR a why names: "seen for api #199"


def of(story, repo_name):
    """The key of a story's session in a repo: "ABC-120 in api"."""
    return f"{story}{IN}{repo_name}"


def per_story(key):
    """True for a key kept per story before ("ABC-120"); "<repo>#<PR>" was always one PR's."""
    return IN not in key and "#" not in key


def repo_named(record):
    """The repo a record kept per story names: its start's PR, else the PR its why names; None when it names none."""
    repo_name, _ = thread.pr_of(record.get("pr"))
    found = NAMED.search(str(record.get("why") or ""))
    return repo_name or (found.group(1) if found else None)


def moved(data):
    """The records by key, each one kept per story under the key of the repo it names; one the repo's key has
    already stays, and one that names no repo stays as it is."""
    named = {key: repo_named(record) if per_story(key) else None for key, record in data.items()}
    kept = {key: record for key, record in data.items() if not named[key]}
    for key, record in data.items():
        if named[key]:
            kept.setdefault(of(key, named[key]), record)
    return kept


def ours(config, record, repo_name):
    """True when a record kept per story that names no repo is the repo's: its session's folder is a clone of it, or
    of no watched repo (its session is gone, or works outside one)."""
    repos = {devsession.place(config, one.get("cwd"))[0] for one in health.files_of(record.get("session"))
             if one.get("cwd")} - {None}
    return not repos or repo_name in repos


def taken_over(config, data, ticket):
    """The key of the record a PR's ticket takes in its repo (ticket: bin/ticketsession.py of_pr()'s), or None: one
    kept under the PR's own key while its story was not known, else one kept per story before that names no repo and
    is the repo's (ours())."""
    own = sorted({of(key, ticket["repo"]) for key in ticket["keys"]} - {ticket["key"]})
    return next((key for key in own if data.get(key)), None) or next(
        (key for key in sorted(ticket["keys"]) if data.get(key) and ours(config, data[key], ticket["repo"])), None)


def read(path):
    """A file of records by ticket (files.read_tables()), its records kept per story under their repos' keys (moved()).
    No lock: a caller may hold the file's."""
    return moved(files.read_tables(path))


def put(path, key, value):
    """One record replaced by `value` (None: it goes), under the file's lock; the records kept per story are written
    under their repos' keys, so one never comes back under a key that was let go."""
    files.put_key(path, key, value, shape=moved)
