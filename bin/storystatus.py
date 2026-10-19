#!/usr/bin/python3
"""A story's session shows its PRs' state in a status line at the bottom of its window, written by code, no Claude
turn. Each check (bin/cardread.py save()) writes <ticket folder>/prs-status.txt, one line per PR of the story, from the
cards it just read: "#107 check red", "#108 2 findings", "#110 waits on #109", "#111 checks running", "#112 nothing
open", "#113 merged" (a PR the last file listed that is no longer open). The session's launch settings name a
statusLine command that prints the file (devhands.with_status()). Only a story whose session runs gets a file.

Why: the maintainer, 2026-10-19, after typing "check the review sessions again" into a story's session to learn its
PRs' state: "I want the impl session to get notified if something meaningful, important to it changes in My PRs", then
"code can send notifications automatically ... not every notification has to be processed by AI".
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from core import files  # noqa: E402
from tickets import api as tickets  # noqa: E402

FILE = "prs-status.txt"                                # in the ticket's folder ($WORK of the session)
CHECKS = {"red": "check red", "running": "checks running"}   # a card's ci state -> its words; others say nothing
LINE = re.compile(r"#(\d+) ")


def story_of(config, repo_name, pr):
    """The story a card's PR is part of (bin/ticketsession.py of_pr()), None for a PR with no ticket."""
    return ticketsession.of_pr(config, repo_name, pr["number"], selfreview.read(config, repo_name, pr["number"]))["ticket"]


def line(config, repo_name, pr, open_branches):
    """One PR's line: its open things joined by " · ", else "nothing open"; open_branches: {head branch: number} of
    the story's open PRs (a PR on another's branch waits on it)."""
    record = selfreview.read(config, repo_name, pr["number"]) or {}
    found = sum(1 for item in record.get("findings") or [] if not item.get("mark"))
    parts = [CHECKS.get((pr.get("ci") or {}).get("state"), ""),
             f"{found} finding{'s' * (found != 1)}" if found else "",
             f"waits on #{open_branches[pr.get('base')]}" if pr.get("base") in open_branches else ""]
    return f"#{pr['number']} " + (" · ".join(part for part in parts if part) or "nothing open")


def previous(path):
    """The numbers the last file listed, in its order."""
    try:
        with open(path, encoding="utf-8") as source:
            return [int(m.group(1)) for m in map(LINE.match, source.read().splitlines()) if m]
    except OSError:
        return []


def by_story(config, repos, running):
    """{story: [(repo name, card)]} of the open PRs of yours in `repos` ({repo name: its cards}) that belong to a story
    in `running` (tickets.started()). The check's status lines and its wakes (bin/storywake.py) both read it."""
    stories = {}
    for repo_name, cards in repos.items():
        for pr in cards.get("mine") or []:
            story = story_of(config, repo_name, pr)
            if story in running:
                stories.setdefault(story, []).append((repo_name, pr))
    return stories


def write(config, repos):
    """The file of each running story with an open PR of yours in `repos` ({repo name: its cards}); a PR the last file
    listed that is not open now reads "merged"."""
    running = tickets.started(config["state_dir"])
    stories = by_story(config, repos, running)
    for story, record in running.items():
        found = stories.get(story, [])
        open_branches = {pr.get("branch"): pr["number"] for _, pr in found}
        lines = [line(config, repo_name, pr, open_branches) for repo_name, pr in found]
        path = os.path.join(tickets.folder(config["state_dir"], record["key"]), FILE)
        shown = {pr["number"] for _, pr in found}
        lines += [f"#{number} merged" for number in previous(path) if number not in shown]
        if lines:
            files.write_text(path, "\n".join(lines) + "\n")
