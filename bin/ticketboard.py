#!/usr/bin/env python3
"""The ticket board as an Extra of the setup: a Claude Code plugin (plugins/ticketboard/ticketboard) listed in this
copy of pr-watch's own marketplace (.claude-plugin/marketplace.json, named "pr-watch"). On installs the plugin for
the user with `claude plugin`; off removes it. PR Watch never depends on it: it only installs and removes it.

A developer's live copy (~/.claude/skills/ticketboard, a link) counts as installed ("linked") and is never touched.
Each call returns the steps to print."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import tools  # noqa: E402
from core.commands import outside  # noqa: E402

MARKET = "pr-watch"
PLUGIN = f"ticketboard@{MARKET}"
LINKED = "ticket board: linked from your copy"


def state(home):
    """"linked" (~/.claude/skills/ticketboard is a link: a developer's copy), "on" (the plugin is installed for
    Claude Code) or "off"."""
    if os.path.islink(os.path.join(home, ".claude", "skills", "ticketboard")):
        return "linked"
    try:
        with open(os.path.join(home, ".claude", "plugins", "installed_plugins.json")) as source:
            return "on" if PLUGIN in (json.load(source).get("plugins") or {}) else "off"
    except (OSError, ValueError, AttributeError):
        return "off"


def run_claude(*arguments):
    """`claude plugin ...`: (ok, the last line it said), or (False, why) when Claude Code is not there."""
    claude = tools.find("claude")
    if not claude:
        return False, "Claude Code was not found"
    done = outside([claude, "plugin", *arguments], timeout=120)
    said = (done.stderr or done.stdout or "").strip().splitlines()
    return done.returncode == 0, said[-1] if said else f"exit {done.returncode}"


def install(repo_dir):
    """Adds this copy of pr-watch as a marketplace and installs the plugin for the user."""
    home = os.path.expanduser("~")
    now = state(home)
    if now == "linked":
        return [LINKED]
    if now == "on":
        return ["ticket board: already installed"]
    for arguments in (("marketplace", "add", repo_dir), ("install", PLUGIN, "--scope", "user")):
        ok, said = run_claude(*arguments)
        if not ok:
            return [f"ticket board: not installed, {said}"]
    return ["ticket board: installed as a Claude Code plugin"]


def remove():
    home = os.path.expanduser("~")
    now = state(home)
    if now == "linked":
        return [LINKED]
    if now == "off":
        return ["ticket board: not installed"]
    ok, said = run_claude("uninstall", PLUGIN, "--scope", "user")
    return ["ticket board: removed"] if ok else [f"ticket board: not removed, {said}"]
