"""errors-history.log: every occurrence of an error, one JSON line each, oldest first, never rewritten (the Logs
sheet's Errors tab). errors.log stays the tracker: one record per distinct error. The maintainer: "add an error log
to the logs then as well"."""
import json
import os

HISTORY_FILE = "errors-history.log"
HISTORY_MAX = 5 * 1024 * 1024                          # bytes; past it the file becomes errors-history.log.1 (one kept)
FIELDS = ("at", "id", "source", "severity", "repo", "message", "detail")


def history_path(state_dir, older=False):
    return os.path.join(state_dir, HISTORY_FILE + (".1" if older else ""))


def append(state_dir, occurrence):
    """Adds one occurrence ({at, id, source, severity, repo, message, detail}, its secrets already blanked out) at
    the end. The caller holds errors.log's lock, so two writers never move the file at once. Readable by this user
    only, as errors.log. Never raises: a failure to report must not stop what failed."""
    path = history_path(state_dir)
    line = json.dumps({key: occurrence.get(key) for key in FIELDS}, ensure_ascii=False) + "\n"
    try:
        if os.path.getsize(path) + len(line.encode()) > HISTORY_MAX:
            os.replace(path, history_path(state_dir, older=True))
    except OSError:                                    # not written yet
        pass
    try:
        fd = os.open(path, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o600)
        with os.fdopen(fd, "a", encoding="utf-8") as out:
            out.write(line)
    except OSError:                                    # a read-only folder, a full disk: errors.log says so
        pass
