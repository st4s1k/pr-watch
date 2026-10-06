"""Git repos a test starts from, made once per run and copied into each sandbox: made(home, name, folders, make).

The first sandbox makes them for real (make(), e.g. test_update's Copies: a copy of this repo committed and tagged,
a bare clone of it and a clone of that, about 2.5 s); each repo's objects are then packed into one file and the
folders kept as the template `name`. Every later sandbox gets a copy of the folders (about 0.3 s), every path into
the first sandbox's folder (a remote's address, a reflog line, FETCH_HEAD) moved to its own, and what make()
returned. A copy that still names the sandbox that made it fails. The templates live beside the install templates
(tests/installs.py store(): the run's folder, or this process's own), each made under a lock of its own.
"""
import fcntl
import json
import os
import shutil
import subprocess

import installs


def made(home, name, folders, make):
    """The git repos `folders` (names in `home`) as make() makes them, made for real by the run's first sandbox and
    copied into every later one; returns what make() returned (JSON)."""
    template = os.path.join(installs.store(), name)
    with open(template + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not os.path.exists(os.path.join(template, "made.json")):
            value = make()
            keep(home, template, folders, value)
            return value
    return copy(template, home, folders)                  # a kept template never changes: copies take no lock


def keep(home, template, folders, value):
    """The repos packed and copied as the template: made.json last, so a half-kept one is none."""
    shutil.rmtree(template, ignore_errors=True)
    os.makedirs(template)
    for folder in folders:
        subprocess.run(["git", "-C", os.path.join(home, folder), "repack", "-a", "-d", "-q"], check=True)
        shutil.copytree(os.path.join(home, folder), os.path.join(template, folder), symlinks=True)
    temporary = os.path.join(template, "made.json.tmp")
    with open(temporary, "w") as out:
        json.dump({"home": home, "value": value}, out)
    os.replace(temporary, os.path.join(template, "made.json"))


def copy(template, home, folders):
    """The template's folders copied into `home`, every path into the sandbox that made them moved (in a file or a
    link); checked."""
    with open(os.path.join(template, "made.json")) as source:
        record = json.load(source)
    made_in, maker = record["home"].encode(), os.path.basename(record["home"]).encode()
    for folder in folders:
        target = os.path.join(home, folder)
        shutil.copytree(os.path.join(template, folder), target, symlinks=True)
        for path in entries(target):
            link = os.path.islink(path)
            if link:
                data = os.readlink(path).encode()
            else:
                with open(path, "rb") as source:
                    data = source.read()
            moved = data.replace(made_in, home.encode())
            if maker in moved:
                raise AssertionError(f"a copied repo names the sandbox that made it: {path}")
            if moved == data:
                continue
            if link:
                os.remove(path)
                os.symlink(moved.decode(), path)
            else:
                with open(path, "wb") as out:
                    out.write(moved)
    return record["value"]


def entries(folder):
    """Every file and link in `folder` (a link to a folder is among os.walk's folders, never followed)."""
    for parent, folders, names in os.walk(folder):
        for name in names + [name for name in folders if os.path.islink(os.path.join(parent, name))]:
            yield os.path.join(parent, name)
