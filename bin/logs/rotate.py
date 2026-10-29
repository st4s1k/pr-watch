"""The daily move of each log into archive/, and the read back of its days."""
import gzip
import os
import re
import shutil
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

ARCHIVE = "archive"
ROTATED = ".rotated"                                   # in archive/: the day of the last move
NOT_ROTATED = ("errors.log",)                          # the Errors tracker's records (state, capped by itself)
ARCHIVE_NAME = re.compile(r"^(?P<name>.+)-(?P<day>\d{4}-\d{2}-\d{2})\.log\.gz$")


def archive_of(state_dir):
    return os.path.join(state_dir, ARCHIVE)


def compress(part, target):
    """`part` appended to `target` as one more gzip member (a second move the same day adds to it), then removed."""
    with open(part, "rb") as source, gzip.open(target, "ab") as out:
        shutil.copyfileobj(source, out)
    os.remove(part)


def move(state_dir, name, day):
    """<name>.log of the state folder into archive/<name>-<day>.log.gz. The rename comes first: a line written
    meanwhile starts a new file (log.append reopens a moved one) and is not in the archive."""
    source = os.path.join(state_dir, name)
    if not os.path.getsize(source):
        return
    stem = name.removesuffix(".log")
    part = os.path.join(archive_of(state_dir), f".{stem}-{day}.part")
    os.rename(source, part)
    compress(part, os.path.join(archive_of(state_dir), f"{stem}-{day}.log.gz"))


def prune(state_dir, today, keep_days):
    """The archives dated before `today` minus `keep_days` go."""
    oldest = (today - timedelta(days=keep_days)).isoformat()
    for name in os.listdir(archive_of(state_dir)):
        found = ARCHIVE_NAME.match(name)
        if found and found.group("day") < oldest:
            os.remove(os.path.join(archive_of(state_dir), name))


def due(state_dir, today, keep_days):
    """Once a day, at the first call of the day: every log of the state folder (not NOT_ROTATED) moves to
    archive/<name>-<yesterday>.log.gz, the archives older than `keep_days` go. None while another holds the lock.
    Never raises: a failure is tried again at the next call."""
    archive, stamp = archive_of(state_dir), today.isoformat()
    try:
        os.makedirs(archive, exist_ok=True)
        marker = os.path.join(archive, ROTATED)
        if read_lines(marker, open) == [stamp]:
            return
        with files.held(os.path.join(archive, ".rotate.lock")) as mine:
            if not mine:
                return
            day = (today - timedelta(days=1)).isoformat()
            for name in sorted(os.listdir(state_dir)):
                if name.endswith(".log") and name not in NOT_ROTATED and os.path.isfile(os.path.join(state_dir, name)):
                    move(state_dir, name, day)
            prune(state_dir, today, keep_days)
            files.write_text(marker, stamp)
    except OSError:
        pass


def read_past(state_dir, name, days, today):
    """The lines of the log `name` (actions.log) in its archived days of the last `days` days, oldest first. A file
    that does not read is left out."""
    stem, lines = name.removesuffix(".log"), []
    for back in range(days, 0, -1):
        path = os.path.join(archive_of(state_dir), f"{stem}-{(today - timedelta(days=back)).isoformat()}.log.gz")
        lines += read_lines(path, gzip.open)
    return lines


def read_days(state_dir, name, days, today):
    """The archived days of the log `name` (read_past), then today's lines."""
    return read_past(state_dir, name, days, today) + read_lines(os.path.join(state_dir, name), open)


def read_lines(path, opener):
    try:
        with opener(path, "rt", errors="replace") as source:
            return source.read().splitlines()
    except (OSError, EOFError):
        return []
