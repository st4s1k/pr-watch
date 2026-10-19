"""A test class whose tests only read: one sandbox and one dashboard for all of them, held to leaving them as found.

    class Cards(ReadOnly):
        @classmethod
        def setUpClass(cls):
            cls.box = Sandbox()
            cls.addClassCleanup(cls.box.close)
            cls.serve()                                  # cls.base, cls.token, cls.url

The class makes its sandbox (cls.box) and starts its dashboard once in setUpClass (serve()), and both end with the
class: tests/parallel.py runs it as one part, so once per class. Each test still opens a page of its own
(tests/browser.py: a browser context, as a new Chrome). After each test, its pages closed, the sandbox's files and
the changes the fake GitHub and the other fakes were asked for must be as they were before it: a test that writes
fails, its name and what it changed said, and goes in a class with a sandbox per test (a later test would read what
it left: a flaky test). A class's own setUp runs first: what it does is no test's change.

What reads write by themselves is no change (moving()): a lock file, gh's answers kept for its next read, a
fake's working folder, and the fakes' records of calls that only read (READS: gh's changes go to mutations.log,
every call to calls.log).
"""
import hashlib
import json
import os
import unittest

KEPT_READS = "gh-etags"                                  # gh's answers kept for its next read (core/ghreads.py)
FAKES = ".fake-gh"
APPLE_CACHE = os.path.join("Library", "Caches", "com.apple.python")   # a Python child whose environment is scrubbed (the
                                                         # setup's gh call) saves its bytecode there, late: no change
WORK_FOLDERS = (os.path.join(FAKES, "tmux"),)            # a fake's folder, made by any call (a read too): what is
                                                         # in it counts, the folder alone does not
READS = {                                                # each fake's record of its calls: the calls that only read
    "calls.log": lambda args: True,                      # gh: every call; its changes are in mutations.log ...
    "mutations.log": lambda args: False,                 # ... each one a change on the fake GitHub
    "claude-auth.log": lambda args: True,                # claude auth status
    "launchctl.log": lambda args: args[:1] == ["print"],
    "tmux.log": lambda args: args[:1] and args[0] in (
        "-V", "has-session", "display-message", "capture-pane", "list-clients", "list-sessions", "ls", "list-panes",
        "show-environment"),
    "brew.log": lambda args: args[:1] and args[0] in ("--version", "--prefix", "list", "info"),
}


def moving(path):
    return path.endswith(".lock") or KEPT_READS in path.split(os.sep) or path.startswith(APPLE_CACHE)


def calls_of(path):
    """The calls a fake's record holds, each one's arguments: a line {"args": [...]}, a change on the fake GitHub
    {"method", "path"} (mutations.log), or the list itself (brew). A last line still being written is not a call yet."""
    found = []
    with open(path) as source:
        for line in source:
            if line.strip() and line.endswith("\n"):
                entry = json.loads(line)
                if isinstance(entry, dict):
                    entry = entry.get("args") or [entry.get("method"), entry.get("path")]
                found.append(entry)
    return found


def files_of(home):
    """{path from home: its content's hash and mode, "link -> target" or "folder"} of everything in the sandbox,
    moving() left out; a fake's record of calls (READS) is its calls, so the new ones can be told apart."""
    found = {}
    for folder, folders, names in os.walk(home):
        folders[:] = [name for name in folders if not moving(os.path.relpath(os.path.join(folder, name), home))]
        for name in folders:
            path = os.path.relpath(os.path.join(folder, name), home)
            if os.path.islink(os.path.join(folder, name)):
                names.append(name)                       # a link to a folder: its target, as a file's link
            elif path not in WORK_FOLDERS:
                found[path] = "folder"
        for name in names:
            full = os.path.join(folder, name)
            path = os.path.relpath(full, home)
            if moving(path):
                continue
            try:
                if os.path.islink(full):
                    found[path] = "link -> " + os.readlink(full)
                elif os.path.dirname(path) == FAKES and name in READS:
                    found[path] = calls_of(full)
                else:
                    with open(full, "rb") as source:
                        found[path] = f"{hashlib.sha1(source.read()).hexdigest()} {os.stat(full).st_mode:o}"
            except OSError:                              # gone while it was read: as good as gone
                continue
    for path in (os.path.join("Library", "Caches"), "Library"):   # the folders only that cache made: no change either
        if found.get(path) == "folder" and not any(other.startswith(path + os.sep) for other in found):
            del found[path]
    return found


def changes(before, after):
    """What changed between two files_of() of a sandbox, a line each: each new call to a fake that is not a read,
    then each file made, changed or deleted."""
    lines = []
    for path in sorted(set(before) | set(after)):
        old, new = before.get(path), after.get(path)
        if old == new:
            continue
        name = os.path.basename(path)
        if isinstance(new, list) and isinstance(old or [], list) and new[:len(old or [])] == (old or []):
            lines += [f"{name}: {' '.join(map(str, args))}" for args in new[len(old or []):] if not READS[name](args)]
            continue
        lines.append(f"{'made' if old is None else 'deleted' if new is None else 'changed'}: {path}")
    return lines


class ReadOnly(unittest.TestCase):
    """A class whose tests only read its one sandbox (cls.box, made in setUpClass): each test is checked for what
    it left."""

    WHOLE = True                                         # tests/parallel.py runs the class as one part

    def __init_subclass__(cls, **kwargs):
        """A class's own setUp, whether it calls super().setUp() or not, is followed by the check's first look."""
        super().__init_subclass__(**kwargs)
        own = cls.__dict__.get("setUp")
        if own:
            def setUp(self):
                own(self)
                if not getattr(self, "looked", False):
                    ReadOnly.setUp(self)
            cls.setUp = setUp

    @classmethod
    def serve(cls, *args, env=None):
        """The class's dashboard on cls.box, started once its own start is over (its first read done: what that
        writes is no test's): cls.proc, cls.base, cls.token and cls.url."""
        cls.proc, cls.base, cls.token, cls.url = cls.box.serve(*args, env=env)

    def setUp(self):
        box = getattr(type(self), "box", None)
        if box is None:
            raise AssertionError(f"{type(self).__name__}: a ReadOnly class makes its sandbox (cls.box) in setUpClass")
        self.looked = True
        before = files_of(box.home)
        self.addCleanup(self.left_as_found, box, before)   # the first cleanup added runs last: after the pages close

    def left_as_found(self, box, before):
        changed = changes(before, files_of(box.home))
        if changed:
            self.fail(f"{self.id()} changed the sandbox its class shares, so a later test would read it: it goes in a "
                      "class with a sandbox per test.\n  " + "\n  ".join(changed))
