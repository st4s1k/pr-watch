#!/usr/bin/python3
"""A session told about a PR that waits on a prompt in its window waits for you: Claude Code's session list says it
waits, and what for (a permission prompt, most often). While it does and an open item of the PR waits on it
(owners.theirs(): not answered yet, or taken):

- each such item's owner line says "Waits for your approval in its window" (bin/owners.py), with Open terminal for a
  window PR Watch started;
- the card has a call (bin/needsyou.py: call()), notified once for the prompt, however many PRs it holds;
- no reminder goes to it, nothing turns red and PR Watch's own session does not take the PR (bin/answerclock.py,
  bin/takeover.py): it cannot answer before you do. Their clocks count again from when the prompt ends.

Why: on 2026-10-09 an Auto-fix session sat from 22:55 on a permission prompt for PR Watch's own command, and three
cards said "Stuck 49 min: … has not answered · nudged at 23:10": nothing said it waited for the maintainer.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import owners  # noqa: E402
from health import api as health  # noqa: E402
from thread import api as thread  # noqa: E402

LINE = "waits for your approval in its window"         # the call's words, after the session's name


def waiting(config, repo_name, number, found=None):
    """{"session", "name", "since"} of the session told about the PR while Claude Code's list shows it waiting
    on a prompt in its window, else None. found: health.sessions(), or a function that gives it (asked only when a
    session was told), None to read it here."""
    told = devtell.of(config, repo_name, number).get("told") or {}
    if not told.get("session"):
        return None
    rows = found() if callable(found) else health.sessions() if found is None else found
    row = health.newest(told["session"], rows)
    if not row or not row.get("waiting"):
        return None
    return {"session": row["session"], "name": row.get("name") or told.get("name") or "", "since": row.get("since")}


def held(entry, still):
    """The items open now (`still`) that wait on the session told (owners.theirs()): the ones its prompt holds up,
    sorted. entry: the PR's threads (thread.of())."""
    at = owners.facts(entry)
    return sorted(one for one in still if owners.theirs(at, one))


def call(config, repo_name, number, found=None):
    """[the card's call] while the session told waits on a prompt and holds an open item, else []: its key is new for
    each prompt and names no PR, and it is shared, so one prompt is notified once (needsyou.announce())."""
    waits = waiting(config, repo_name, number, found)
    if not waits:
        return []
    if not held(thread.of(config["state_dir"], repo_name, number), owners.open_now(config, repo_name, number)):
        return []
    return [{"key": f"approval:{waits['session']}:{waits['since']}", "id": "", "shared": True,
             "text": f"{waits['name'] or 'its session'} {LINE}"}]
