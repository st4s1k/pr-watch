#!/usr/bin/env python3
"""The skills an older install linked into a copy of pr-watch (the app, or a checkout): what that copy shipped, as
the merge base of bin/skillsync.py. An older install linked ~/.claude/skills/<name> into the app or the checkout; its
next sync copies the skill out, with the edits made through that link."""
import os
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from skills.skillfiles import digest, files  # noqa: E402

MANIFEST = "skills.sha256"                               # what an app shipped in skills/ (bin/build-app.sh)


def old_base(folder, name):
    """The merge base of a skill linked into an older app, from that app's own files: {rel: (sha256, path or None)}.
    Its skills.sha256 says what it shipped (an edited file has only its hash then); an app from before that file
    has only its times: a file changed after its VERSION file was written is an edit, its base unknown."""
    here = files(os.path.join(folder, "skills", name))
    try:
        with open(os.path.join(folder, MANIFEST)) as source:
            shipped = dict(reversed(line.rstrip("\n").split("  ", 1)) for line in source if "  " in line)
    except OSError:
        shipped = None
    if shipped is None:
        try:
            since = os.stat(os.path.join(folder, "VERSION")).st_mtime + 2
        except OSError:
            since = None
        return {rel: ("?", None) if since and os.stat(path).st_mtime > since else (digest(path), path)
                for rel, path in here.items()}
    base, prefix = {}, f"skills/{name}/"
    for rel, sha in shipped.items():
        if rel.startswith(prefix):
            path = here.get(rel[len(prefix):])
            base[rel[len(prefix):]] = (sha, path if path and digest(path) == sha else None)
    return base


def checkout(folder):
    return os.path.exists(os.path.join(folder, ".git"))


def committed(folder, name, work):
    """A checkout's skill as its HEAD has it (the release it runs), written into `work`: {rel: path}. Its working
    tree may hold edits made through an older install's link."""
    listing = subprocess.run(["git", "-C", folder, "ls-tree", "-r", "HEAD", "--", f"skills/{name}"],
                             capture_output=True, text=True, timeout=60, check=True)
    found = {}
    for line in listing.stdout.splitlines():
        meta, _, path = line.partition("\t")
        shown = subprocess.run(["git", "-C", folder, "show", f"HEAD:{path}"], capture_output=True, timeout=60,
                               check=True)
        rel = path[len(f"skills/{name}/"):]
        found[rel] = os.path.join(work, rel)
        os.makedirs(os.path.dirname(found[rel]), exist_ok=True)
        with open(found[rel], "wb") as out:
            out.write(shown.stdout)
        os.chmod(found[rel], 0o755 if meta.split()[0] == "100755" else 0o644)
    return found
