"""records.py: what the runner's Python parts share for their own files: a JSON record read and saved in one step (never
half written), a record changed or an entry added to it under a lock (two at once both kept), a short name made
from a title, and a new file under a name not taken yet. groom.py and docsweep.py use it."""
import copy
import fcntl
import json
import os
import re
import tempfile


def load(path, empty):
    """The JSON record at <path>; a copy of <empty> when it is not there or not JSON."""
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return copy.deepcopy(empty)


def save(path, record):
    """<record> written to <path> in one step: a reader never sees half of it."""
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), prefix=f".{os.path.basename(path)}.", suffix=".tmp")
    with os.fdopen(fd, "w") as f:
        json.dump(record, f, indent=1)
    os.replace(tmp, path)


def update(path, empty, change):
    """The record changed by <change>(record), which edits it in place, and saved. Under a lock: two at once keep both."""
    with open(path + ".lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        record = load(path, empty)
        change(record)
        save(path, record)


def append(path, empty, kind, entry):
    """<entry> added at the end of the record's <kind> list. Under a lock: a session that notes two things at once
    keeps both."""
    update(path, empty, lambda record: record.setdefault(kind, []).append(entry))


def slug(title):
    """A title's first 40 letters and digits, small, joined by "-"."""
    return re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")[:40].rstrip("-")


def write_new(folder, stem, ext, text):
    """<text> in <folder>/<stem><ext>, or <stem>-2<ext>, -3 … when that name is taken: never over a file already
    there. Its path."""
    os.makedirs(folder, exist_ok=True)
    n = 1
    while True:
        path = os.path.join(folder, f"{stem}{'' if n == 1 else f'-{n}'}{ext}")
        try:
            with open(path, "x") as f:
                f.write(text)
            return path
        except FileExistsError:
            n += 1
