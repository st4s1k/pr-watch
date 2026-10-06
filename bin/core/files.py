"""Files: PR Watch's own files written whole or not at all, and one writer at a time (locked()). A feature's tests give
it a temporary state folder (tests/kit.py), so the real files are the stand-in here."""
import contextlib
import fcntl
import json
import os
import random
import time


def write_text(path, text):
    """Writes a file whole or not at all: a new file next to it, then renamed over it, so a reader (or a crash, or a
    full disk) never leaves half a file. Each writer has its own temporary file. Raises OSError (a read-only folder,
    a full disk); the old file then stays as it was."""
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    tmp = os.path.join(folder, f".{os.path.basename(path)}.{random.getrandbits(48):012x}.tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o666)   # the umask decides, as open() did before
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as out:
            out.write(text)
        os.replace(tmp, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.remove(tmp)
        raise


class locked:
    """`with locked(path):` holds <path>.lock (flock) while it reads, changes and writes `path`. The watcher, the
    dashboard and the review sessions all change the same state files; without the lock a writer that read a file
    before another saved it would write it back without that change."""

    def __init__(self, path):
        self.lock_path = path + ".lock"

    def __enter__(self):
        os.makedirs(os.path.dirname(os.path.abspath(self.lock_path)), exist_ok=True)
        self.handle = open(self.lock_path, "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)
        return self

    def __exit__(self, *exc):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()


def write_json(path, data):
    write_text(path, json.dumps(data, indent=1, sort_keys=True))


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
