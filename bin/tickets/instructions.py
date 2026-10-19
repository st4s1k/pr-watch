"""Your instructions: your own rules and skills on top of PR Watch's skill pr-implement, set in Settings › Tickets. A
plain list, kept in <state_dir>/instructions/list.json and written whole under its lock: {"items": [{"id", "where":
"" for every repo or a watched repo's name, "kind": "file" | "skill" | "text", "value"}]}, in the order you added
them. A file is a path on the Mac, read fresh at each start; a skill is one installed in ~/.claude/skills; a text is
kept beside the list as <name>.md (no long text in config.json), its "value" that name. A text may carry "reach":
"story": only the story's session reads it, not the private reviews (extraprompt.py); no "reach" is every session that
reads your instructions. Each change is a line in
settings.log, so Activity shows it. The start reads the list through extraprompt.py."""
from __future__ import annotations

import os
import re
import sys
from typing import Callable, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log  # noqa: E402

FOLDER, FILE = "instructions", "list.json"             # in the state folder; also the texts, <name>.md
KINDS = {"file": "File", "skill": "Skill", "text": "Text"}   # each kind, and its word on the list
OWN = "pr-implement"                                   # PR Watch's own skill: it always runs, never one of yours
EVERY = "Every repo"                                   # the word of an instruction for every repo ("where": "")
NAME = re.compile(r"[^a-z0-9]+")                       # what a text's name leaves out of its first words
NAME_WORDS = 5                                         # a text's name: its first words, as many
STORY = "story"                                        # a text's "reach": the story's session alone


def home() -> str:
    """Your home folder: the skills and a path with ~ are read from it (the tests give their own)."""
    return os.path.expanduser("~")


def folder(state_dir: str) -> str:
    return os.path.join(state_dir, FOLDER)


def path(state_dir: str) -> str:
    return os.path.join(folder(state_dir), FILE)


def text_file(state_dir: str, name: str) -> str:
    return os.path.join(folder(state_dir), name + ".md")


def skill_file(name: str, at: str | None = None) -> str:
    return os.path.join(at or home(), ".claude", "skills", name, "SKILL.md")


def expanded(value: str, at: str | None = None) -> str:
    """A file's path as written ("~/Notes/rules.md"), with ~ as your home folder."""
    return os.path.join(at or home(), value[2:]) if value.startswith("~/") else value


def items(state_dir: str) -> list:
    """Every instruction, in the order you added them; [] before the first."""
    found = files.read_json(path(state_dir)).get("items")
    return [one for one in found or [] if isinstance(one, dict) and one.get("kind") in KINDS]


def skills(at: str | None = None) -> list:
    """The names of the skills installed in ~/.claude/skills (a folder with its SKILL.md), but PR Watch's own."""
    where = os.path.dirname(os.path.dirname(skill_file("x", at)))
    try:
        names = os.listdir(where)
    except OSError:
        return []
    return sorted(name for name in names if name != OWN and os.path.isfile(skill_file(name, at)))


def gone(state_dir: str, item: dict, at: str | None = None) -> str:
    """"" while the instruction's file, skill or text is there; else the words its ticket's row says."""
    value = item.get("value") or ""
    if item["kind"] == "file":
        return "" if os.path.isfile(expanded(value, at)) else f"your rules file is gone: {value}"
    if item["kind"] == "skill":
        return "" if os.path.isfile(skill_file(value, at)) else f"your skill is gone: {value}"
    return "" if os.path.isfile(text_file(state_dir, value)) else f"your rules text is gone: {value}.md"


def text_of(state_dir: str, name: str) -> str:
    try:
        with open(text_file(state_dir, name), encoding="utf-8") as kept:
            return kept.read()
    except OSError:
        return ""


def listed(state_dir: str, repos: Sequence[str], at: str | None = None) -> dict:
    """Settings › Tickets' list: {"items": each with its "text" (a text's words), "gone" (gone()'s words, "") and
    "watched" (False for a repo no longer watched: it applies to no start), "repos": the watched repos' names,
    "skills": skills()}."""
    shown = [dict(one, gone=gone(state_dir, one, at), watched=not one["where"] or one["where"] in repos,
                  **({"text": text_of(state_dir, one["value"])} if one["kind"] == "text" else {}))
             for one in items(state_dir)]
    return {"items": shown, "repos": list(repos), "skills": skills(at)}


def checked(asked: dict, repos: Sequence[str], kind: str, at: str | None = None, was: str = "") -> tuple:
    """(where, value) of an instruction as asked; ValueError with why, in Settings' words. was: its repo before an
    edit, kept even when it is no longer watched."""
    where, value = str(asked.get("where") or ""), str(asked.get("value") or "").strip()
    if where and where not in repos and where != was:
        raise ValueError(f"{where} is not one of your repos")
    if not value:
        raise ValueError({"file": "Write the file's path", "skill": "Pick a skill", "text": "Write the text"}[kind])
    if kind == "file" and not value.startswith(("/", "~/")):
        raise ValueError("Write the file's whole path, from / or ~/")
    if kind == "file" and not os.path.isfile(expanded(value, at)):
        raise ValueError(f"No file at {value}")
    if kind == "skill" and value not in skills(at):
        raise ValueError(f"No installed skill named {value}")
    return where, value


def reach_of(asked: dict, kind: str, was: str = "") -> str:
    """A text's reach as asked: STORY or "" (every session that reads it); `was` when not asked. ValueError for another
    word, or for STORY on a file or a skill."""
    reach = asked["reach"] if "reach" in asked else was
    if reach not in ("", STORY):
        raise ValueError("A text is read by every session or by the story's session only")
    if reach and kind != "text":
        raise ValueError("Only a text can be for the story's session alone")
    return reach


def name_for(state_dir: str, text: str, taken: list) -> str:
    """A new text's file name: its first words, made unique ("use-assertj-never-hamcrest", then "-2")."""
    base = NAME.sub("-", " ".join(text.lower().split()[:NAME_WORDS])).strip("-")[:48] or "text"
    name, more = base, 1
    while name in taken or os.path.exists(text_file(state_dir, name)):
        more += 1
        name = f"{base}-{more}"
    return name


def said(item: dict) -> str:
    """An instruction in settings.log's words: "file ~/Notes/rules.md (Every repo)"."""
    only = " for the story's session only" if item.get("reach") == STORY else ""
    return f"{item['kind']} {item['value']} ({item['where'] or EVERY}){only}"


def change(state_dir: str, how: Callable[[list], str]) -> tuple:
    """Runs how(list) -> (the line for settings.log) on the kept list, under its lock, and writes it back: (200,
    {"ok": True}) or (400, {"ok": False, "message"}) with a ValueError's why."""
    os.makedirs(folder(state_dir), exist_ok=True)
    try:
        with files.locked(path(state_dir)):
            kept = items(state_dir)
            line = how(kept)
            files.write_json(path(state_dir), {"items": kept})
    except ValueError as why:
        return 400, {"ok": False, "message": str(why)}
    log.log_action(state_dir, f"config changed: your instructions: {line}", log.SETTINGS_LOG)
    return 200, {"ok": True}


def add(state_dir: str, asked: dict, repos: Sequence[str], at: str | None = None) -> tuple:
    """Add a file, a skill or a text ({"kind", "where", "value", "reach"}; a text's "value" is its words), at the list's
    end."""
    kind = str(asked.get("kind") or "")
    if kind not in KINDS:
        return 400, {"ok": False, "message": f"No kind {kind!r}: {', '.join(KINDS)}"}

    def adding(kept: list) -> str:
        where, value = checked(asked, repos, kind, at)
        reach = reach_of(asked, kind)
        if kind == "text":
            value, words = name_for(state_dir, value, [one["value"] for one in kept if one["kind"] == "text"]), value
            files.write_text(text_file(state_dir, value), words.rstrip() + "\n")
        item = {"id": max([one.get("id") or 0 for one in kept] + [0]) + 1, "where": where, "kind": kind, "value": value,
                **({"reach": reach} if reach else {})}
        kept.append(item)
        return said(item) + " added"
    return change(state_dir, adding)


def found(kept: list, asked: dict) -> dict:
    item = next((one for one in kept if one.get("id") == asked.get("id")), None)
    if item is None:
        raise ValueError("That instruction is gone already: Settings shows the list again")
    return item


def edit(state_dir: str, asked: dict, repos: Sequence[str], at: str | None = None) -> tuple:
    """Edit one ({"id", "where", "value", "reach"}): its kind stays, and its reach unless asked; a text's words are
    written to its file."""
    def editing(kept: list) -> str:
        item = found(kept, asked)
        where, value = checked(asked, repos, item["kind"], at, was=item["where"])
        reach = reach_of(asked, item["kind"], item.get("reach") or "")
        if item["kind"] == "text":
            files.write_text(text_file(state_dir, item["value"]), value.rstrip() + "\n")
            value = item["value"]
        item.update(where=where, value=value)
        item.pop("reach", None)
        if reach:
            item["reach"] = reach
        return said(item) + " edited"
    return change(state_dir, editing)


def remove(state_dir: str, asked: dict, repos: Sequence[str] = (), at: str | None = None) -> tuple:
    """× on one ({"id"}): it goes, and a text's file with it."""
    def removing(kept: list) -> str:
        item = found(kept, asked)
        kept.remove(item)
        if item["kind"] == "text":
            try:
                os.remove(text_file(state_dir, item["value"]))
            except FileNotFoundError:
                pass
        return said(item) + " removed"
    return change(state_dir, removing)
