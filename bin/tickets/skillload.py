"""The skills a session on a ticket has from its first message: PR Watch's own (pr-implement), every skill your
instructions name for the repo (extraprompt.chosen), and the code and test skills those point to. Written to
<ticket folder>/skills.md at each start; the launch gives the file to Claude Code's --append-system-prompt-file
(bin/devhands.py), so the text is in the session's context before its first tool call and no session depends on
remembering to call a skill (2026-10-15, the maintainer: "why are you not reading the skills beforehand?"). A hook
could not carry it: Claude Code keeps only 10,000 characters of a hook's output in the context."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import extraprompt, instructions  # noqa: E402

FILE = "skills.md"                                     # in the ticket's folder, written at each start
POINTED_TO = ("writing-std", "code-style-rules", "verify-changes")   # code, test and writing skills a skill may name
TOP = ("# Skills loaded for this session\n\nPR Watch loaded them at your start: follow them as if you had called "
       "each one. Where two differ and your user added instructions.md, it decides which "
       "wins (it says so at its top). A skill's own folder, below its name, holds the files it points to.\n")
PART = "## Skill: {name}\n\nIts folder: {folder}\n\n{text}\n"


def names(state_dir: str, repo: str, skill: str, at: str | None = None) -> list:
    """`skill`, then each skill your instructions name for `repo` (every repo's first), then each of POINTED_TO that a
    skill before it names (again for each one added); each once, in that order. Installed ones only, apart from
    `skill` itself."""
    named = [one["value"] for one in extraprompt.chosen(instructions.items(state_dir), repo) if one["kind"] == "skill"]
    found = [skill]
    for name in named:
        if name not in found and os.path.isfile(instructions.skill_file(name, at)):
            found.append(name)
    grown = True
    while grown:                                       # a pointed-to skill may point to another
        grown = False
        for name in POINTED_TO:
            if name not in found and os.path.isfile(instructions.skill_file(name, at)) \
                    and any(name in _read(instructions.skill_file(one, at)) for one in found[1:]):
                found.append(name)
                grown = True
    return found


def write(state_dir: str, repo: str, folder: str, skill: str, at: str | None = None) -> str:
    """<folder>/skills.md for a start in `repo`: each skill of names() with its text, as it is installed now. Its
    path; "" when `skill` itself is not installed (nothing to load, the start goes on as before)."""
    target, parts = os.path.join(folder, FILE), []
    for name in names(state_dir, repo, skill, at):
        where = instructions.skill_file(name, at)
        text = _read(where)
        if text:
            parts.append(PART.format(name=name, folder=os.path.dirname(where), text=text.strip()))
    if not parts:
        if os.path.exists(target):                     # an old start's: the launch is given none
            os.remove(target)
        return ""
    files.write_text(target, "\n".join([TOP, *parts]))
    return target


def _read(path: str) -> str:
    try:
        with open(path, encoding="utf-8", errors="replace") as kept:
            return kept.read()
    except OSError:
        return ""
