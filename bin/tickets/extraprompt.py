"""The extra prompt of PR Watch's session on a ticket: your instructions (instructions.py) on top of its skill,
pr-implement. One module, so Fix can take the same list later with one line.

At each start chosen() takes every repo's instructions first, then the repo's own, each in the list's order, so the
repo's win where they differ (the rules model: most specific wins). write() puts them in the ticket's folder as
instructions.md, each file and text read fresh, and gives the sentence the first prompt adds. Yours win over
pr-implement where they differ, a skill too (the maintainer, 2026-10-15: "they should take priority over defaults");
the skills load at the start (skillload.py). The one exception: a skill's step that asks or waits for your user's
word goes by PR Watch's switch for that step.
The first prompt only names that file: a long text on tmux's command line would not start. A file, a skill or a text
that is gone raises Gone: no start, and the ticket's row says which. The guard stays above them all: whatever they
say, it refuses a merge, a push to main or another branch, and a write in your checkout.
A text with the reach "story" is for the story's session alone: the private reviews read instructions-shared.md, the
same page without such texts (rules.py), never instructions.md."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import instructions  # noqa: E402

FILE = "instructions.md"                               # in the ticket's folder, written at each start
SHARED = "instructions-shared.md"                      # beside it: without the texts for the story's session alone
TOP = ("# Your user's instructions\n\n"
       "They come on top of the {skill} skill and win over it, in this order: where two differ, the later one wins "
       "(a repo's own come after every repo's). That holds for a file, a text and a skill alike, and for the "
       "branch's name, commits, the PR's title and description, scope, the order of the work and what to check. Only "
       "pr-watch's limits stand above them: never merge, push to main or another branch than your own, or work in "
       "the person's checkout, and in Jira, only a comment or a move on your own tickets. A guard refuses those commands: leave a step "
       "the guard refuses out, never try it.\n\n"
       "One exception, for a skill's step that asks or waits for your user's word: where a switch of pr-watch's is "
       "on for that step (Build by itself, Merge, a Jira move set to by itself), the switch wins and you go on. "
       "With the switch off, ask on the ticket's row with the ask command, as the {skill} skill says. A step that "
       "needs your user at their terminal or their IDE is left out.\n\n"
       "Your user's Build it, or Build by itself on, is their word to push your branch and open its PR, ready, as "
       "the {skill} skill's build ends: no skill's \"only push when told to\" holds it back. A skill's notes file in "
       "the tickets folder (such as a WORK.md) is never written there: your $WORK/plan.md and notes.md stand for "
       "it.\n")
OF_SKILL = ("The {name} skill is loaded in your system prompt from the start: follow it. Where it differs from the "
            "{skill} skill, the {name} skill wins. Its steps to ask or wait for your user's word follow that rule at "
            "the top, and the step and ask commands stay: pr-watch's row and card read them. What it says about "
            "another session of your user's, their checkout or their terminal does not apply here. A decision "
            "record that differs from the ticket is still a question for your user.")
HEADS = {"file": "the file {value}", "skill": "the skill {value}", "text": "their text"}   # each part's heading
LINE = ("Your user added their own instructions on top of the {skill} skill: they win over it. Read {path} before "
        "you start, and follow them in its order. The skills it names are in your system prompt already. Only "
        "pr-watch's limits stand above them.")


class Gone(Exception):
    """An instruction's file, skill or text is gone: the words its ticket's row says."""


def chosen(items: list, repo: str) -> list:
    """The instructions for `repo`: every repo's first, then its own, each in the list's order."""
    return [one for one in items if not one.get("where")] + [one for one in items if one.get("where") == repo]


def body(state_dir: str, item: dict, skill: str, at: str | None = None) -> str:
    """What one part says: a file's or a text's words as they are now, a skill's as one that wins over `skill`."""
    if item["kind"] == "skill":
        return OF_SKILL.format(name=item["value"], skill=skill)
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


def forget(target: str) -> None:
    """A page of a start before goes."""
    try:
        os.remove(target)
    except FileNotFoundError:
        pass


def write(state_dir: str, repo: str, folder: str, skill: str, at: str | None = None) -> str:
    """At a start in `repo`: the instructions written to <folder>/instructions.md, and without the texts for the
    story's session alone to <folder>/instructions-shared.md (none left: no such file); the sentence the first prompt
    adds (LINE); "" with none for that repo, and the pages of a start before go. Raises Gone."""
    target, shared = os.path.join(folder, FILE), os.path.join(folder, SHARED)
    picked = chosen(instructions.items(state_dir), repo)
    everyone = [one for one in picked if one.get("reach") != instructions.STORY]
    for kept, page_of in ((target, picked), (shared, everyone)):
        if page_of:
            files.write_text(kept, page(state_dir, page_of, skill, at))
        else:
            forget(kept)
    return LINE.format(skill=skill, path=target) if picked else ""
