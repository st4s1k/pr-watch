#!/usr/bin/python3
"""Where an installed skill lives and what it holds: ~/.claude/skills/<name>, a link to its copy in
<state_dir>/skills/<name>; the release's files that copy came from in <state_dir>/skills-base/<name>; the skills of a
copy of pr-watch in its skills/ folder. Read by the sync (bin/skillsync.py), the record of the edits taken in
(bin/skilltaken.py) and a clash's (bin/skillclash.py, bin/skilltalk.py)."""
import hashlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

SKIP = {".DS_Store"}
WHY = {"pr-review": "how Claude reviews a PR",         # what each skill gives: its line in the setup's Check step
       "jira-ticket": "Claude reads the ticket behind a PR",
       "writing-std": "Claude writes plain text people understand: messages, comments, tickets",
       "check-reference": "Claude reads your reference repos",
       "pr-fix": "the session Auto-fix starts fixes and pushes your PRs by PR Watch's rules",
       "pr-implement": "PR Watch's own session plans a ticket you start and builds its PR",
       "pr-conflict": "PR Watch's conflict session solves a conflict with main on a PR of yours",
       "pr-check": "PR Watch's check session fixes a required check of yours that stays red",
       "write-ticket": "Claude writes a Jira ticket in one plain layout, from what you give it"}


def home():
    return os.path.expanduser("~")


def link_path(name):
    return os.path.join(home(), ".claude", "skills", name)


def copy_dir(config, name=""):
    return os.path.join(config["state_dir"], "skills", name) if name else os.path.join(config["state_dir"], "skills")


def base_dir(config, name):
    return os.path.join(config["state_dir"], "skills-base", name)


def names(folder):
    """The skills in a copy of pr-watch (its skills/ folder): its folders, never a file there (skills/.taken.json)."""
    skills = os.path.join(folder, "skills")
    return {name for name in os.listdir(skills) if os.path.isdir(os.path.join(skills, name))} \
        if os.path.isdir(skills) else set()


def digest(path):
    with open(path, "rb") as source:
        return hashlib.sha256(source.read()).hexdigest()


def files(folder):
    """{relative path: absolute path} of the files under `folder` (none when it is not there)."""
    found = {}
    for where, _, entries in os.walk(folder) if folder and os.path.isdir(folder) else ():
        for entry in entries:
            path = os.path.join(where, entry)
            if entry not in SKIP and os.path.isfile(path):
                found[os.path.relpath(path, folder)] = path
    return found
