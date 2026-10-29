"""Files: PR Watch's own files written whole or not at all, one writer at a time (locked()), read back (a broken one
kept aside and said: read_own()), and the lock files that say what runs (held(), taken(); their names: runlocks.py). A feature's tests give it a temporary state folder (tests/kit.py), so the real files
are the stand-in here."""
import contextlib
import fcntl
import json
import os
import random
import shutil
import sys
import threading
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.commands import outside  # noqa: E402
from core.log import one_line  # noqa: E402

STATE_SOURCE = "state"                                 # the Errors panel's source of a broken state file
LOCK_SECONDS = 120.0                                   # s locked() waits for another's lock before it gives up
_HELD = threading.local()                              # the lock files this thread holds: {path: how many times}


def _held():
    if not hasattr(_HELD, "paths"):
        _HELD.paths = {}
    return _HELD.paths


class LockWait(RuntimeError):
    """Another process held a lock for LOCK_SECONDS: gave up. Not an OSError, which callers catch and let pass."""


def write_text(path, text, keep_mode=False):
    """Writes a file whole or not at all: a new file next to it, then renamed over it, so a reader (or a crash, or a
    full disk) never leaves half a file. Each writer has its own temporary file. keep_mode: the old file's permissions
    (a file of someone else's, as ~/.claude.json) go to the new one. Raises OSError (a read-only folder, a full disk);
    the old file then stays as it was."""
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    tmp = os.path.join(folder, f".{os.path.basename(path)}.{random.getrandbits(48):012x}.tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o666)   # the umask decides, as open() did before
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as out:
            out.write(text)
        if keep_mode and os.path.exists(path):
            shutil.copymode(path, tmp)
        os.replace(tmp, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.remove(tmp)
        raise


def holder(fd):
    """Who holds the lock file open as `fd`: "pid 123 (its command)", "pid 123 (gone)" or "an unknown process"."""
    pid = os.pread(fd, 32, 0).decode(errors="replace").strip()
    if not pid.isdigit():
        return "an unknown process"
    command = outside(["ps", "-p", pid, "-o", "command="], timeout=10).stdout.strip()
    return f"pid {pid} ({command or 'gone'})"


class locked:
    """`with locked(path):` holds <path>.lock (flock) while it reads, changes and writes `path`. The watcher, the
    dashboard and the review sessions all change the same state files; without the lock a writer that read a file
    before another saved it would write it back without that change. The thread that holds it takes it again at once
    (as an RLock); another's lock is waited for LOCK_SECONDS, then LockWait names its pid and command. The lock file
    holds the holder's pid."""

    def __init__(self, path):
        self.lock_path = path + ".lock"
        self.key = os.path.abspath(self.lock_path)
        self.nested = False

    def __enter__(self):
        held = _held()
        if self.key in held:                           # a second flock in this process would wait on the first forever
            held[self.key] += 1
            self.nested = True
            return self
        os.makedirs(os.path.dirname(self.key), exist_ok=True)
        self.fd = os.open(self.lock_path, os.O_RDWR | os.O_CREAT, 0o666)   # not truncated: a waiter keeps the pid
        end = time.monotonic() + LOCK_SECONDS
        while True:
            try:
                fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() >= end:
                    who = holder(self.fd)
                    os.close(self.fd)
                    raise LockWait(f"{os.path.basename(self.lock_path)} is held by {who} for over "
                                   f"{round(LOCK_SECONDS)} s: gave up") from None
                time.sleep(0.2)
        os.ftruncate(self.fd, 0)
        os.pwrite(self.fd, f"{os.getpid()}\n".encode(), 0)
        held[self.key] = 1
        return self

    def __exit__(self, *exc):
        held = _held()
        if self.nested:
            held[self.key] -= 1
            return
        del held[self.key]
        fcntl.flock(self.fd, fcntl.LOCK_UN)
        os.close(self.fd)


@contextlib.contextmanager
def held(path, wait=0):
    """`with held(path, wait) as mine:` holds the lock file `path` (flock) while the block runs; mine is False when
    another holds it still after `wait` s (0: one try), and the block then runs without it."""
    with open(path, "w") as handle:
        end = time.monotonic() + wait
        while True:
            try:
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() >= end:
                    yield False
                    return
                time.sleep(0.2)
        yield True


def taken(path):
    """True while another holds the lock file `path` (False when its folder is not there: nothing ran)."""
    try:
        with open(path, "a") as handle:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)      # let go when the file closes
    except BlockingIOError:
        return True
    except OSError:
        return False
    return False


def write_json(path, data):
    write_text(path, json.dumps(data, indent=1, sort_keys=True))


def read_json(path):
    """A JSON file's object, as written; {} when there is none, it does not read, or it holds no object."""
    try:
        with open(path) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def read_own(path, report, default=None, kind=dict, state_dir=None):
    """A state file of pr-watch's own (JSON), or `default` ({}) when it is not there. One that does not parse, or
    is not a `kind`, is broken: it is kept as <file>.broken (the one before replaced), the caller starts again from
    `default` and writes a new one at its next save, and the Errors panel says so once (a warning through `report`,
    prwatch.report's arguments: nothing of yours is lost, the file only remembers what pr-watch saw). One that cannot
    be read (no permission) is an error there, and left where it is."""
    default = {} if default is None else default
    try:
        with open(path, encoding="utf-8") as saved:
            data = json.load(saved)
        if isinstance(data, kind):
            return data
        why = f"it holds a {type(data).__name__}, not a {kind.__name__}"
    except FileNotFoundError:
        return default
    except ValueError as failure:                      # not JSON (UnicodeDecodeError is one too)
        why = f"it is not valid JSON ({one_line(failure, 120)})"
    except OSError as failure:
        report(STATE_SOURCE, "error", f"{os.path.basename(path)} cannot be read: {failure.strerror or failure}",
               detail=path, fix_hint=f"Give your user read and write access to {os.path.dirname(path)}.",
               state_dir=state_dir)
        return default
    kept = path + ".broken"
    try:
        os.replace(path, kept)
    except FileNotFoundError:                          # another reader kept it a moment ago
        return default
    except OSError as failure:
        kept = f"not kept ({failure.strerror or failure})"
    report(STATE_SOURCE, "warning", f"{os.path.basename(path)} was broken and was started again",
           detail=f"{path}: {why}; kept as {kept}",
           fix_hint="Nothing to do: pr-watch rebuilds it at its next check. The broken copy is kept next to it "
                    "for a bug report (Support bundle).", state_dir=state_dir)
    return default


def read_tables(path):
    """A JSON file of objects by key (a feature's file of one entry per PR): {key: object}, a value that is no object
    left out; {} when there is none, or it does not read."""
    return {key: value for key, value in read_json(path).items() if isinstance(value, dict)}


def put_key(path, key, value, shape=None):
    """One entry of such a file replaced by `value` (None: it goes), under its lock; shape(entries), when given, is
    written for the entries read (a file whose keys changed form: bin/devsession/tiekey.py)."""
    with locked(path):
        data = (shape or dict)(read_tables(path))
        data.pop(key, None)
        write_json(path, {**data, **({key: value} if value else {})})


def drop_keys(path, keys):
    """The entries of these keys go from such a file, under its lock. Returns the keys dropped."""
    if not keys or not os.path.exists(path):
        return []
    with locked(path):
        data = read_tables(path)
        dropped = sorted(set(keys) & set(data))
        if dropped:
            write_json(path, {key: value for key, value in data.items() if key not in dropped})
    return dropped


def drop_closed(path, repo_name, open_numbers):
    """In a file of {"<repo name>#<number>": ...} (a feature's file of one entry per PR), that repo's PRs no longer
    open go."""
    drop_keys(path, [key for key in read_tables(path) if key.rsplit("#", 1)[0] == repo_name
                     and int(key.rsplit("#", 1)[1]) not in open_numbers])


def keep_only(path, wanted):
    """A file of {key: {id: …}}: only the ids wanted[key] holds stay, under its lock; a key left empty goes."""
    if not os.path.exists(path):
        return
    with locked(path):
        data = read_tables(path)
        kept = {key: {one: value for one, value in entries.items() if one in wanted.get(key, ())}
                for key, entries in data.items()}
        kept = {key: entries for key, entries in kept.items() if entries}
        if kept != data:
            write_json(path, kept)


def sweep_temp(folder, older=3600, now=None):
    """Removes the temporary files write_text left in `folder` (".<name>.<random>.tmp") when its process was killed
    mid-write (a repo's read stopped at its time limit): those older than `older` seconds. Returns how many."""
    gone, now = 0, now or time.time()
    try:
        names = os.listdir(folder)
    except OSError:
        return 0
    for name in names:
        path = os.path.join(folder, name)
        try:
            if name.startswith(".") and name.endswith(".tmp") and now - os.path.getmtime(path) > older:
                os.remove(path)
                gone += 1
        except OSError:
            pass
    return gone
