#!/usr/bin/env python3
"""A skill's "How it works": its SKILL.md (the board's README for the ticket board) cut into numbered steps, each with
its one-line gist, and the other sections that apply throughout. The Extras step of the setup shows it in a panel
(dashboard/ui/skillhow/). It reads your installed copy, else the release's; nothing is written, except a TEAM.md
made from TEAM.example.md when you open it and have none.

    GET  /api/setup/skill?name=<skill>   sections(): {name, source, steps, throughout, paths, edited}
    POST /api/setup/reveal-skill         {name, file: "SKILL.md"|"TEAM.md"}: the file shown in Finder
    GET  /api/setup/board-preview        {src}: dashboard/img/ticketboard-preview.png as a data address (the page's
                                         policy allows no other image); 404 without it
"""
import base64
import difflib
import os
import re
import shutil
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import installed  # noqa: E402
from core.commands import outside  # noqa: E402
from skills.skillfiles import base_dir, copy_dir  # noqa: E402

BOARD = "ticketboard"
STEP = re.compile(r"^## (\d+)\.\s+(.*)$")
NAME = re.compile(r"^[a-z0-9][a-z0-9-]*$")
FILES = ("SKILL.md", "TEAM.md")
GIST = 200                                              # characters of a step's gist


def body_of(text):
    """The text without its frontmatter, its first HTML comment and its H1."""
    text = re.sub(r"\A---\n.*?\n---\n", "", text, flags=re.S)
    text = re.sub(r"<!--.*?-->\n?", "", text, count=1, flags=re.S)
    return re.sub(r"^# .*\n", "", text.lstrip("\n"), count=1)


def parts(text):
    """[(line it starts at, heading or None, [body lines])] of the text's `## ` sections (a fenced line is no heading);
    the one before the first heading has heading None."""
    found, fenced = [(0, None, [])], False
    for at, line in enumerate(text.splitlines()):
        fenced ^= line.startswith("```")
        if not fenced and line.startswith("## "):
            found.append((at, line, []))
        else:
            found[-1][2].append(line)
    return found


def gist(lines):
    first = next((line.strip() for line in lines if line.strip()), "")
    return first.strip("*_ ")[:GIST]


def split(text):
    """(steps, throughout): `## N. title` sections are steps; the others, with what comes before the first one,
    apply throughout. Each has its text; a step its number, title and gist; `start` is its line in `text`."""
    steps, throughout = [], []
    for start, heading, lines in parts(text):
        body = "\n".join(lines).strip("\n") if heading else body_of("\n".join(lines)).strip("\n")
        step = STEP.match(heading or "")
        if step:
            steps.append({"n": int(step.group(1)), "title": step.group(2), "gist": gist(lines), "text": body, "start": start})
        elif heading:
            throughout.append({"title": heading[3:], "text": body, "start": start})
        elif body.strip():
            throughout.append({"title": "Before the steps", "text": body, "start": start})
    return steps, throughout


def paths_of(config, name):
    """(the SKILL.md (README.md) to read, whether it is your installed copy). The board has no copy: its release's."""
    if name == BOARD:
        return os.path.join(installed.REPO_DIR, "plugins", "ticketboard", "ticketboard", "README.md"), False
    mine = os.path.join(copy_dir(config, name), "SKILL.md")
    if os.path.isfile(mine):
        return mine, True
    return os.path.join(installed.REPO_DIR, "skills", name, "SKILL.md"), False


def read(path, mode="r"):
    try:
        with open(path, mode, **({} if "b" in mode else {"encoding": "utf-8"})) as source:
            return source.read()
    except OSError:
        return None


def edited(config, name, text, steps):
    """{"lines": how many lines differ from the release's file your copy came from, "step": the first changed
    line's step number or None} when your copy differs; else None."""
    base = read(os.path.join(base_dir(config, name), "SKILL.md"))
    if base is None or base == text:
        return None
    old, new = base.splitlines(), text.splitlines()
    changes = [op for op in difflib.SequenceMatcher(None, old, new, autojunk=False).get_opcodes() if op[0] != "equal"]
    first = changes[0][3] if changes else 0
    inside = [step["n"] for step in steps if step["start"] <= first]
    return {"lines": sum(max(i2 - i1, j2 - j1) for _, i1, i2, j1, j2 in changes), "step": inside[-1] if inside else None}


def sections(config, name):
    """The skill `name`'s steps and throughout sections, or None when there is no such skill."""
    path, installed = paths_of(config, name)
    text = read(path)
    if text is None:
        return None
    steps, throughout = split(text)
    team = os.path.join(copy_dir(config, name), "TEAM.md") if name == "ticket-workflow" and installed else None
    return {"name": name, "source": "installed" if installed else "release",
            "steps": [{k: v for k, v in step.items() if k != "start"} for step in steps],
            "throughout": [{k: v for k, v in part.items() if k != "start"} for part in throughout],
            "paths": {"skill": path, "team": team}, "edited": edited(config, name, text, steps) if installed else None}


def skill_route(query, state_dir):
    name = (query.get("name") or [""])[0]
    found = sections({"state_dir": state_dir}, name) if NAME.match(name) else None
    return (200, found) if found else (404, {"ok": False, "message": "no such skill"})


def reveal_route(request, state_dir):
    """Shows SKILL.md (the installed copy's, else the release's) or TEAM.md in Finder; a TEAM.md you have none of is
    made from TEAM.example.md first."""
    config, name, file = {"state_dir": state_dir}, str(request.get("name") or ""), str(request.get("file") or "")
    path, installed = paths_of(config, name) if NAME.match(name) else (None, False)
    if file not in FILES or not path or not os.path.isfile(path) or (file == "TEAM.md" and not installed):
        return 400, {"ok": False, "message": "which file?"}
    target = path if file == "SKILL.md" else os.path.join(os.path.dirname(path), "TEAM.md")
    example = os.path.join(os.path.dirname(path), "TEAM.example.md")
    if not os.path.exists(target) and os.path.isfile(example):
        shutil.copyfile(example, target)
    done = outside(["open", "-R", target], timeout=30)
    ok = done.returncode == 0
    return (200, {"ok": True, "message": f"{file} shown in Finder"}) if ok else \
        (500, {"ok": False, "message": f"Finder did not open: {(done.stderr or done.stdout).strip()[:200]}"})


def preview_route(query, state_dir):
    picture = read(os.path.join(installed.REPO_DIR, "dashboard", "img", "ticketboard-preview.png"), "rb")
    if picture is None:
        return 404, {"ok": False, "message": "no picture"}
    return 200, {"src": "data:image/png;base64," + base64.b64encode(picture).decode()}


ROUTES = {("GET", "/api/setup/skill"): skill_route, ("POST", "/api/setup/reveal-skill"): reveal_route,
          ("GET", "/api/setup/board-preview"): preview_route}
