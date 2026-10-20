"""install.sh once per starting state, copied into every sandbox that starts the same way: box.install().

The first sandbox that starts from a given state runs ./install.sh for real, and what that changed in its folder is
kept as the state's template; every later sandbox with the same start gets a copy of it: the files the install
wrote, every path into the template's folder moved to its own folder and the template's id (a label, a file name)
to its own, and the install's output as it was said. The start is the sandbox's files, the options and the
environment, with its own folder, its id and its ports left out, and each time near the sandbox's start (the
fixtures' {{now-5m}}, a pause's end, a clock) taken as its distance from that start; a test that changes anything
before it installs (a config edit, a seeded file, a clock) has a start of its own. A file the install wrote is the
template's, with the template's times in it (when its log lines say it ran).

A copy is checked before a test sees it: no file of the sandbox may name another sandbox's folder or the template's
id, and no link may point outside its folder or the repo (strays()); one that does fails the install. A sandbox with
something running in it (a dashboard) installs for real, and an install that failed or left a job running (the
fake launchd ran the watcher) is never kept: those run for real every time.

The templates live in the folder tests/run.sh names for the whole run (PR_WATCH_TEST_INSTALLS), each made
under a lock of its own (a part that needs one being made waits for it); a module run alone keeps them for its own
process. tests/test_install still installs from scratch.
"""
import atexit
import fcntl
import stat
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
from datetime import datetime, timedelta, timezone

import budget
import clone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
DEFAULT = ("--no-app", "--no-wait")
QUIET = {"FAKE_LAUNCHCTL_NO_RUN": "1"}                   # the watcher is loaded, never run: nothing keeps running
STAMP = re.compile(rb"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ")   # a time as the fixtures' {{now-5m}} fill it
HHMM = re.compile(rb"\b(\d\d):(\d\d)\b")                   # and their {{hhmm}}
NEAR = timedelta(days=2)                                  # a time this near the sandbox's start counts from it
FIXTURES = os.path.join(".fake-gh", "fixtures") + os.sep
SANDBOX = re.compile(rb"pr-watch-sandbox-\w+")            # a sandbox's folder by its name (tests/sandbox.py)
NOT_THE_START = ("PR_WATCH_DASH_PORTS",)                  # each sandbox's own; install.sh never reads them
_store = None


def store():
    """The run's folder of templates, or this process's own (removed when it ends)."""
    global _store
    if _store is None:
        _store = os.environ.get("PR_WATCH_TEST_INSTALLS")
        if not _store:
            _store = tempfile.mkdtemp(prefix="pr-watch-installs-")
            atexit.register(shutil.rmtree, _store, True)
    return _store


def install(box, options=DEFAULT, env=None):
    """./install.sh with `options` in the sandbox (env: on top of its own, by default the watcher not run), or a copy
    of the same install into it; a CompletedProcess either way."""
    env = QUIET if env is None else env
    if busy(box):                                         # what it writes meanwhile is no part of an install
        return box.run(["./install.sh", *options], env=env)
    key = start(box, options, env)
    template = os.path.join(store(), key)
    with open(template + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if os.path.exists(os.path.join(template, "install.json")):
            return copy(box, template)
        before = files(box.home)
        done = box.run(["./install.sh", *options], env=env)
        if done.returncode == 0 and not busy(box):
            keep(box, template, before, done)
        return done


def busy(box):
    """Something runs in the sandbox: a dashboard it started, a job the fake launchd or tmux started."""
    return any(proc.poll() is None for proc in box.processes) or bool(box.jobs())


def start(box, options, env):
    """The key of the sandbox's start: its files, the options and the environment, as general() writes them."""
    digest = hashlib.sha256()
    every = {name: value for name, value in dict(box.env, **env).items() if name not in NOT_THE_START}
    digest.update(general(box, "", json.dumps([REPO, list(options), sorted(every.items())]).encode())[1])
    for path, (kind, mode, data) in sorted(files(box.home).items()):
        path, data = general(box, path, data)
        digest.update(json.dumps([path, kind, mode & 0o111]).encode() + b"\0" + data)
    return digest.hexdigest()[:20]


def general(box, path, data):
    """(path, data) of a file of the sandbox with its own folder and id as placeholders, and each time near its start
    as the distance from it: the same for two sandboxes that start the same way a few seconds apart."""
    data = moved(data, box.home, "{{home}}", box.id, "{{id}}")
    data = STAMP.sub(lambda found: since(box.filled, found.group()), data)
    if path.startswith(FIXTURES):                         # an hour and minute in a fixture is only ever {{hhmm}}
        start = box.filled.hour * 60 + box.filled.minute
        data = HHMM.sub(lambda found: b"{{hhmm%+d}}" % ((int(found[1]) * 60 + int(found[2]) - start) % 1440), data)
    return moved(path.encode(), box.home, "{{home}}", box.id, "{{id}}").decode(), data


def since(start, stamp):
    """A time as its distance from `start` ({{start-300s}}) when it is near it; any other as it is."""
    try:
        moment = datetime.strptime(stamp.decode(), "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    except ValueError:
        return stamp
    if abs(moment - start) > NEAR:
        return stamp
    return b"{{start%+ds}}" % round((moment - start).total_seconds())


def moved(data, home, new_home, sandbox_id, new_id):
    """`data` (bytes) with each path into `home` moved to `new_home`, and the id to `new_id`, in one pass."""
    pattern = re.compile(re.escape(home.encode()) + b"|" + re.escape(sandbox_id.encode()))
    return pattern.sub(lambda found: (new_home if found.group() == home.encode() else new_id).encode(), data)


def files(home):
    """{relative path: (kind, mode, bytes)} of everything in the folder: a file's contents, a link's target, a
    folder's nothing."""
    found = {}
    for folder, folders, names in os.walk(home):
        for name in folders + names:
            path = os.path.join(folder, name)
            relative, mode = os.path.relpath(path, home), os.lstat(path).st_mode
            if stat.S_ISLNK(mode):
                found[relative] = ("link", mode, os.readlink(path).encode())
            elif stat.S_ISDIR(mode):
                found[relative] = ("folder", mode, b"")
            elif stat.S_ISREG(mode):                      # never a socket or a pipe a process left
                with open(path, "rb") as source:
                    found[relative] = ("file", mode, source.read())
    return found


def keep(box, template, before, done):
    """What the install changed in the sandbox, kept as the template: install.json last, so a half-kept one is none."""
    after = files(box.home)
    shutil.rmtree(template, ignore_errors=True)
    os.makedirs(os.path.join(template, "files"))
    changed = []
    for path, (kind, mode, data) in sorted(after.items()):
        if before.get(path) == (kind, mode, data):
            continue
        changed.append({"path": path, "kind": kind, "mode": mode & 0o7777})
        if kind != "folder":
            with open(os.path.join(template, "files", hashlib.sha256(path.encode()).hexdigest()), "wb") as out:
                out.write(data)
    record = {"home": box.home, "id": box.id, "changed": changed, "gone": sorted(set(before) - set(after)),
              "args": done.args, "returncode": done.returncode, "stdout": done.stdout, "stderr": done.stderr}
    temporary = os.path.join(template, "install.json.tmp")
    with open(temporary, "w") as out:
        json.dump(record, out)
    os.replace(temporary, os.path.join(template, "install.json"))


def copy(box, template):
    """The template's install, copied into the sandbox with every path moved to its own folder; checked for strays."""
    with open(os.path.join(template, "install.json")) as source:
        record = json.load(source)

    def here(data):
        return moved(data, record["home"], box.home, record["id"], box.id)
    for path in record["gone"]:
        remove(os.path.join(box.home, here(path.encode()).decode()))
    folders = []
    for entry in record["changed"]:
        target = os.path.join(box.home, here(entry["path"].encode()).decode())
        if entry["kind"] == "folder":
            os.makedirs(target, exist_ok=True)
            folders.append((target, entry["mode"]))
            continue
        remove(target)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        kept = os.path.join(template, "files", hashlib.sha256(entry["path"].encode()).hexdigest())
        with open(kept, "rb") as source:
            original = source.read()
        data = here(original)
        if entry["kind"] == "link":
            os.symlink(data.decode(), target)
        elif data == original:                            # names no sandbox: shares the template's data
            clone.file(kept, target)
            os.chmod(target, entry["mode"])
        else:
            with open(target, "wb") as out:
                out.write(data)
            os.chmod(target, entry["mode"])
    for folder, mode in reversed(folders):                # last, deepest first: a folder it made read-only is full
        os.chmod(folder, mode)
    found = strays(box.home, also=(record["id"],))
    if found:
        raise AssertionError("a copied install names what is not its own: " + "; ".join(found))
    budget.count("install_copies")
    said = [here(record[name].encode()).decode() for name in ("stdout", "stderr")]
    return subprocess.CompletedProcess(record["args"], record["returncode"], *said)


def remove(path):
    if os.path.islink(path) or os.path.isfile(path):
        os.remove(path)
    elif os.path.isdir(path):
        shutil.rmtree(path)


def strays(home, also=()):
    """What in the sandbox at `home` points outside it, one line each: a file or a link that names another sandbox's
    folder or one of `also`, a link to a place outside the folder and the repo."""
    own = os.path.basename(home).encode()
    found = []
    for path, (kind, _, data) in sorted(files(home).items()):
        names = sorted({name.decode() for name in SANDBOX.findall(data) if name != own}
                       | {word for word in also if word.encode() in data or word in path})
        if names:
            found.append(f"{path} names {', '.join(names)}")
        if kind == "link":
            target = os.path.normpath(os.path.join(home, os.path.dirname(path), data.decode()))
            if not any(target == place or target.startswith(place + os.sep) for place in (home, REPO)):
                found.append(f"{path} points to {data.decode()}")
    return found
