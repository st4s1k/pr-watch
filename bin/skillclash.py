#!/usr/bin/python3
"""A skill edit that clashes with a release, as the sync (bin/skillsync.py) finds it (found()). Two kinds (KINDS):

    both     you and the release changed the same lines: yours stays active, the release's waits next to it as
             <file>.new (an edit the release took in already never gets here: bin/skilltaken.py)
    breaks   an edited script of a skill (PARSERS: .py, .sh; the app and the skill run them) no longer parses, while
             the release's copy does

Each is one Errors line, said once, and a clash in <state_dir>/skill-clashes.json that the watcher settles with the
session that made the edit, or else with you (bin/skilltalk.py). Its Errors line resolves by itself once it is gone
(the .new deleted or the same as yours, or the script parses). Yours stays active meanwhile; nothing is deleted.

skill-clashes.json: {"<skill>/<file>@<sha256 of the other side, 12>": {id, skill, file, kind, path, other, error,
status (found, asked, waits, settled), at, session, name, channel, sent, from, why, notified, settledAt}}: one per
file and side, so the same clash is never said or asked twice.
"""
import ast
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
from core import files  # noqa: E402
from skills.api import skillfiles as _skillfiles  # noqa: E402
base_dir, copy_dir, digest = _skillfiles.base_dir, _skillfiles.copy_dir, _skillfiles.digest

SOURCE = "updates"                                     # in the Errors panel
FILE = "skill-clashes.json"                            # in the state folder
FOUND, ASKED, WAITS, SETTLED = "found", "asked", "waits", "settled"   # a clash's status, in that order
ASKING = ("Yours stays active. PR Watch asks the Claude session that made the edit to settle it, and tells you if it "
          "needs you.")


def python_error(path):
    try:
        with open(path, encoding="utf-8") as source:
            ast.parse(source.read(), path)
    except SyntaxError as failure:
        return f"line {failure.lineno}: {failure.msg}"
    except (OSError, ValueError) as failure:
        return prwatch.one_line(failure, 200)
    return None


def shell_error(path):
    done = prwatch.outside(["bash", "-n", path], timeout=30)
    return None if done.returncode == 0 else prwatch.one_line(done.stderr or f"exit {done.returncode}", 200)


PARSERS = {".py": python_error, ".sh": shell_error}   # a skill's scripts, each with its parse check


def parse_error(path):
    """Why the script at `path` does not parse, or None (it does, it is gone, or it is no script)."""
    check = PARSERS.get(os.path.splitext(path)[1])
    return check(path) if check and os.path.isfile(path) else None


def both_gone(clash):
    path, new = clash["path"], clash["path"] + ".new"
    return not (os.path.isfile(path) and os.path.isfile(new)) or digest(path) == digest(new)


def breaks_gone(clash):
    return not parse_error(clash["path"])


KINDS = {
    "both": {"line": "Skill {skill}: kept both versions of {file}", "gone": both_gone,
             "title": "your edit of {file} and the update changed the same lines",
             "what": "You edited the skill {skill}. The update changed the same lines of {path}. Yours stays active; "
                     "the update's copy is next to it: {other}.",
             "ask": "Which should stay, or how should they be combined? Write the result into {path}, then delete "
                    "{other}.",
             "settle": "Yours stays active. Read the talk, keep in yours what should stay, then delete the .new file."},
    "breaks": {"line": "Skill {skill}: your edit of {file} does not parse", "gone": breaks_gone,
               "title": "your edit of {file} no longer parses",
               "what": "You edited the skill {skill}. {path} no longer parses ({error}), and the app and the skill run "
                       "it. The update's copy: {other}.",
               "ask": "Fix it so it parses, or take what you need from the update's copy.",
               "settle": "Yours stays active. Fix it so it parses, or copy the update's over it."},
}


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return {key: clash for key, clash in files.read_tables(path(config)).items() if clash.get("kind") in KINDS}


def change(config, key, fields, new=False):
    """The clash `key` added (new: False when it is there already) or its fields changed; True when written."""
    with files.locked(path(config)):
        data = read(config)
        if (key in data) == new:
            return False
        data[key] = fields if new else dict(data[key], **fields)
        files.write_text(path(config), json.dumps(data, indent=1, sort_keys=True) + "\n")
        return True


def stamp(now):
    return (now or prwatch.clock()).strftime(prwatch.STAMP)


def words(clash, part):
    """A sentence of the clash's kind (KINDS), filled in."""
    return KINDS[clash["kind"]][part].format(**{**clash, "error": clash.get("error") or ""})


def say(config, clash, why=None, talk=None):
    """The clash's Errors line: what clashes and where; once it waits for you, why and the talk's file too."""
    detail = [f"it does not parse: {clash['error']}"] if clash.get("error") else []
    if why:
        detail += [f"waits for you: {why}"] + ([f"the talk: {talk}"] if talk else [])
    detail += [f"yours (active): {clash['path']}", f"the update's: {clash['other']}"]
    prwatch.report(SOURCE, "warning", words(clash, "line"), detail="\n".join(detail), state_dir=config["state_dir"],
                   fix_hint=words(clash, "settle") if why else ASKING)


def found(config, name, present, kept, now=None):
    """At a sync of the skill `name` (present: the rels of its copy now): each file kept in two versions (a <rel>.new
    next to it, an older one's too) and each kept edit (kept: the rels of yours that stay) of a script that no longer
    parses while the release's copy does, one Errors line and a clash for the watcher. One found again (the same file
    and other side) is neither said nor asked again."""
    copy, base = copy_dir(config, name), base_dir(config, name)
    both = [rel[:-4] for rel in present if rel.endswith(".new") and rel[:-4] in present]
    clashes = [("both", rel, os.path.join(copy, rel + ".new"), None) for rel in both]
    clashes += [("breaks", rel, os.path.join(base, rel), error) for rel, error in
                ((rel, parse_error(os.path.join(copy, rel))) for rel in kept if rel not in both)
                if error and not parse_error(os.path.join(base, rel))]
    for kind, rel, other, error in clashes:
        side = digest(other if kind == "both" else os.path.join(copy, rel))[:12]
        clash = {"skill": name, "file": rel, "kind": kind, "path": os.path.join(copy, rel), "other": other,
                 "error": error, "status": FOUND, "at": stamp(now), "id": f"{name}-{rel.replace('/', '-')}-{side}"}
        if change(config, f"{name}/{rel}@{side}", clash, new=True):
            say(config, clash)


def taken_in(config, name, rels):
    """Files of the skill `name` now as the release has them, as it holds their edit already: a "kept both versions"
    said before is resolved (the watcher settles their clash: no .new is left)."""
    for rel in rels:
        prwatch.recovered(SOURCE, KINDS["both"]["line"].format(skill=name, file=rel), state_dir=config["state_dir"])
