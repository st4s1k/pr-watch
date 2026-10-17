"""What the asking of reviewers keeps, in <state_dir>/reviewask/, so a restart keeps it:

    turns.json   {"<repo name>": {"last": the login Ask for reviewers asked last there, "at": when}}: the next PR asks the next one
    again.json   {"<repo name>#<number>": {"head": the head they were asked at, "asked": [logins], "at": when}}:
                 once per push

Written by the watcher's check, one writer at a time; a PR no longer open goes at the next check that read its
repo."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

FOLDER = "reviewask"


def path(state_dir, name):
    return os.path.join(state_dir, FOLDER, f"{name}.json")


def last_asked(state_dir, repo_name):
    """The login Ready asked last in that repo, or ""."""
    return (files.read_tables(path(state_dir, "turns")).get(repo_name) or {}).get("last") or ""


def turn_taken(state_dir, repo_name, login, at):
    files.put_key(path(state_dir, "turns"), repo_name, {"last": login, "at": at})   # its lock makes the folder


def asked_at(state_dir, key, head):
    """The logins asked again at this head of the PR; [] after a new push."""
    found = files.read_tables(path(state_dir, "again")).get(key) or {}
    return list(found.get("asked") or []) if found.get("head") == head else []


def asked_again(state_dir, key, head, logins, at):
    files.put_key(path(state_dir, "again"), key, {"head": head, "asked": sorted(logins), "at": at})


def forget(state_dir, repo_name, open_numbers):
    """The records of that repo's PRs no longer open go."""
    files.drop_closed(path(state_dir, "again"), repo_name, open_numbers)
