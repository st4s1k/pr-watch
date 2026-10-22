#!/usr/bin/python3
"""The skill edits pr-watch took in. A Claude session edits an installed skill (<state_dir>/skills/<name>,
bin/skillsync.py); once that edit is brought into this repo's skills/ (made neutral), `record` writes the installed
file's sha256 into skills/.taken.json, which ships with the release: {"<skill>/<file>": ["<sha256>", ...]}. Only
hashes: no text of an installed copy reaches the repo. A file may be taken in several times: older hashes stay.

At an update, an installed file whose sha256 the new release lists holds an edit the release has already: it takes
the release's copy quietly, or goes when the release dropped it (take(): no Errors line, one actions.log line), the
installed one kept in <state_dir>/skill-edits/<time>-taken/<skill>/<file>. Nothing is deleted. On another Mac the
hashes never match: its updates merge as before.

Usage:
    skilltaken.py record <state_dir> [<skill>...]   each edited installed file that differs from this repo's skills/
                                                    (of every skill, or of those named) recorded as taken in
"""
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
import skillclash  # noqa: E402
from skills.api import skillfiles as _skillfiles  # noqa: E402
base_dir, copy_dir, digest, files, names = _skillfiles.base_dir, _skillfiles.copy_dir, _skillfiles.digest, _skillfiles.files, _skillfiles.names

FILE = ".taken.json"                                   # in skills/: a file, never a skill (skillfiles.names)
KEPT = "skill-edits"                                   # in the state folder: the installed copies a release replaced


def path(folder):
    return os.path.join(folder, "skills", FILE)


def read(folder):
    """{"<skill>/<file>": {sha256, ...}} of the copy of pr-watch in `folder`; {} when it has none or it is broken."""
    try:
        with open(path(folder)) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return {}
    return {key: set(hashes) for key, hashes in data.items() if isinstance(hashes, list)} \
        if isinstance(data, dict) else {}


def record(state_dir, chosen=(), repo=None):
    """Each installed file of the skills `chosen` (all of the repo's when none) that holds an edit (not as the release
    it came from: <state_dir>/skills-base) and whose text differs from the repo's file of that name: its sha256 added
    to the repo's skills/.taken.json. A file the repo does not have was not taken in, and a .new is the release's own.
    Returns the "<skill>/<file>" newly recorded."""
    repo, config = repo or prwatch.REPO_DIR, {"state_dir": state_dir}
    taken, added = read(repo), []
    for name in chosen or sorted(names(repo)):
        theirs, base = files(os.path.join(repo, "skills", name)), files(base_dir(config, name))
        for rel, mine in sorted(files(copy_dir(config, name)).items()):
            key, sha = f"{name}/{rel}", digest(mine)
            if rel in theirs and sha != digest(theirs[rel]) and sha not in taken.get(key, ()) \
                    and not (rel in base and sha == digest(base[rel])):
                taken.setdefault(key, set()).add(sha)
                added.append(key)
    if added:
        prwatch.write_text(path(repo), json.dumps({key: sorted(hashes) for key, hashes in sorted(taken.items())},
                                                  indent=1) + "\n")
    return added


def take(config, name, ours, theirs, now=None):
    """Before an update's merge of the skill `name`: each installed file (ours: {rel: path}) whose sha256 this release
    (prwatch.REPO_DIR) lists as taken in, and that is not the release's already, copied to
    <state_dir>/skill-edits/<time>-taken/<name>/<rel> and made as the release has it (theirs: {rel: path}; one the
    release dropped goes). Its "kept both versions" Errors line, from before, is resolved. Returns ours as the merge
    sees it."""
    listed = read(prwatch.REPO_DIR)
    quiet = [rel for rel, mine in sorted(ours.items()) if digest(mine) in listed.get(f"{name}/{rel}", ())
             and not (rel in theirs and digest(theirs[rel]) == digest(mine))]
    if not quiet:
        return ours
    at = (now or prwatch.clock()).astimezone().strftime("%Y%m%d-%H%M%S")
    kept = os.path.join(config["state_dir"], KEPT, f"{at}-taken", name)
    for rel in quiet:
        os.makedirs(os.path.dirname(os.path.join(kept, rel)), exist_ok=True)
        shutil.copy2(ours[rel], os.path.join(kept, rel))
    prwatch.log_action(config["state_dir"], f"skill {name}: {', '.join(quiet)} now as the release has them (it took "
                                            f"your edit in already); yours kept in {kept}")
    skillclash.taken_in(config, name, quiet)
    return {rel: theirs[rel] if rel in quiet else mine for rel, mine in ours.items()
            if rel not in quiet or rel in theirs}


def main(argv):
    if len(argv) < 2 or argv[0] != "record":
        print(__doc__.split("Usage:\n", 1)[1].rstrip(), file=sys.stderr)
        return 2
    added = record(os.path.expanduser(argv[1]), argv[2:])
    print("\n".join(f"taken in: {key}" for key in added) or "nothing new to record")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
