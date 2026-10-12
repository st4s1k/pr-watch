"""The extra prompt of PR Watch's session on a ticket: your instructions (instructions.py) on top of its skill,
pr-implement. One module, so Fix can take the same list later with one line.

At each start chosen() takes every repo's instructions first, then the repo's own, each in the list's order, so the
repo's win where they differ (the rules model: most specific wins). write() puts them in the ticket's folder as
instructions.md, each file and text read fresh, and gives the sentence the first prompt adds. A skill only adds checks:
where it differs, pr-implement's steps hold (the plan, the questions, the push and the draft PR, Jira).
The first prompt only names that file: a long text on tmux's command line would not start. A file, a skill or a text
that is gone raises Gone: no start, and the ticket's row says which. The guard stays above them all: whatever they
say, it refuses a merge, a push to main or another branch, and a write in your checkout."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import instructions  # noqa: E402

FILE = "instructions.md"                               # in the ticket's folder, written at each start
TOP = ("# Your user's instructions\n\n"
       "They come on top of the {skill} skill, in this order: where two differ, the later one wins (a repo's own "
       "come after every repo's). A skill is different: it only adds checks, and the {skill} skill's steps hold "
       "over it. None of them lifts pr-watch's limits: never merge, push to main or another branch, or work in "
       "the person's checkout. A guard refuses those commands.\n")
AS_RULES = ("Use the {name} skill as rules only: what to look for and check, such as code and test style, scope and "
            "one commit. Its steps, folders and other sessions do not apply here. Where it says otherwise, the "
            "{skill} skill's step holds. That covers the plan and the stop at planned, the questions to your user, "
            "and the step and ask commands. It also covers the branch, the push, the draft PR and Jira: PR Watch "
            "moves the ticket itself. A decision record that differs from the ticket is still a question for your "
            "user.")
HEADS = {"file": "the file {value}", "skill": "the skill {value}", "text": "their text"}   # each part's heading
LINE = ("Your user added their own instructions on top of the {skill} skill, the one exception to never using their "
        "own. Read {path} before you start, and follow them in its order. A skill it names only adds checks, never "
        "its steps, folders or sessions: the {skill} skill's steps hold. None of them lifts pr-watch's limits.")


class Gone(Exception):
    """An instruction's file, skill or text is gone: the words its ticket's row says."""


def chosen(items: list, repo: str) -> list:
    """The instructions for `repo`: every repo's first, then its own, each in the list's order."""
    return [one for one in items if not one.get("where")] + [one for one in items if one.get("where") == repo]


def body(state_dir: str, item: dict, skill: str, at: str | None = None) -> str:
    """What one part says: a file's or a text's words as they are now, a skill's as rules under `skill`'s steps."""
    if item["kind"] == "skill":
        return AS_RULES.format(name=item["value"], skill=skill)
    where = instructions.expanded(item["value"], at) if item["kind"] == "file" else \
        instructions.text_file(state_dir, item["value"])
    with open(where, encoding="utf-8", errors="replace") as kept:
        return kept.read().strip()


def page(state_dir: str, items: list, skill: str, at: str | None = None) -> str:
    """instructions.md: TOP, then a numbered part per instruction. Raises Gone for the first one gone."""
    parts = [TOP.format(skill=skill)]
    for number, item in enumerate(items, 1):
        why = instructions.gone(state_dir, item, at)
        if why:
            raise Gone(why)
        head = HEADS[item["kind"]].format(value=item["value"])
        words = body(state_dir, item, skill, at)
        parts.append(f"## {number}. {item.get('where') or instructions.EVERY}: {head}\n\n{words}\n")
    return "\n".join(parts)


def write(state_dir: str, repo: str, folder: str, skill: str, at: str | None = None) -> str:
    """At a start in `repo`: the instructions written to <folder>/instructions.md, and the sentence the first prompt
    adds (LINE); "" with none for that repo, and an instructions.md of a start before goes. Raises Gone."""
    target, picked = os.path.join(folder, FILE), chosen(instructions.items(state_dir), repo)
    if not picked:
        try:
            os.remove(target)
        except FileNotFoundError:
            pass
        return ""
    files.write_text(target, page(state_dir, picked, skill, at))
    return LINE.format(skill=skill, path=target)
