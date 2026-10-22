#!/usr/bin/env python3
"""The setup's two optional Extras beyond the review skills, both off by default: the ticket-workflow skill and the
ticket board (a Claude Code plugin, bin/skills/ticketboard.py). What the Extras step shows (state), what ./install.sh
--check lists (checks) and what `setup.py skills|ticket-board` does (run)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402
import skillsync  # noqa: E402
from skills.api import ticketboard  # noqa: E402

SKILL = "ticket-workflow"


def state():
    """The Extras step's two switches: {"ticketWorkflow": installed for Claude, "ticketBoard": "off"|"on"|"linked"}."""
    return {"ticketWorkflow": skillsync.state(prwatch.settings_or_defaults(), SKILL) in ("copy", "old"),
            "ticketBoard": ticketboard.state(os.path.expanduser("~"))}


def checks(where):
    """Each Extra as one "optional" line for the setup's Check list: never "missing", they are off by default.
    `where`: how to turn them on in the app."""
    now = state()
    action = "setup" if prwatch.APP else None

    def line(key, flag, text):
        return {"group": "optional", "state": "optional", "text": f"{text} not installed (optional)", "key": key,
                "fix": where if prwatch.APP else f"./install.sh --{flag} (or {where})", "action": action}
    skill = {"group": "optional", "state": "ok", "text": f"skill {SKILL} installed", "fix": None, "action": None,
             "key": f"skill:{SKILL}"} if now["ticketWorkflow"] else line(f"skill:{SKILL}", SKILL, f"skill {SKILL}")
    board = line("ticketboard", "ticket-board", "ticket board") if now["ticketBoard"] == "off" else {
        "group": "optional", "state": "ok", "fix": None, "action": None, "key": "ticketboard",
        "text": ticketboard.LINKED if now["ticketBoard"] == "linked" else "ticket board installed"}
    return [skill, board]


def run(action, argv):
    """`setup.py skills [--force] [--dry-run] [--ticket-workflow [--only-extras]]` and `setup.py ticket-board [--off]`:
    the steps to print."""
    if action == "ticket-board":
        return ticketboard.remove() if "--off" in argv else ticketboard.install(prwatch.REPO_DIR)
    chosen = (SKILL,) if "--ticket-workflow" in argv else ()
    return skillsync.install(prwatch.load(), force="--force" in argv, dry="--dry-run" in argv, extras=chosen,
                             only=chosen if "--only-extras" in argv else None)


def flags(options, board=None):
    """install.sh's flags for the setup page's answers ({"skills", "ticketWorkflow", "ticketBoard"}). `board`: the
    board's state before ("off", "on" or "linked"; read when not given). The board is installed only when it was off
    (an installed or linked one is left as it is, and brings no skill with it); off removes it only when it was on."""
    before = board or state()["ticketBoard"]
    found = ["--skills"] if options.get("skills") else []
    if options.get("ticketBoard") and before == "off":
        found.append("--ticket-board")                 # the board needs the skill: install.sh installs both
    elif options.get("ticketWorkflow"):
        found.append("--ticket-workflow")
    if options.get("ticketBoard") is False and before == "on":
        found.append("--no-ticket-board")
    return found
