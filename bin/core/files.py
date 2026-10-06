"""Files: PR Watch's own files written whole or not at all. A feature's tests give it a temporary state folder
(tests/kit.py), so the real files are the stand-in here."""
import contextlib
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
