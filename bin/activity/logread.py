"""The logs the Logs sheet follows (GET /api/logs): events.log, what the watcher saw on GitHub, and
errors-history.log, every error as it happened. One entry a line, oldest first; each entry's n is its byte offset in
the file, so a follow reads only what came after its last answer (end), and Show older asks for what lies before its
first entry. The days kept in archive/ (bin/logs/) come before today's file: their entries count back from 0, the last
of yesterday's -1 (an n below 0 is a place in the archive, not a byte). The maintainer: "events log needs a design overhaul btw, it
shouldn't be a separate window".
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "bin"))
from core import clock, github, log  # noqa: E402
from errors import api as errors_api  # noqa: E402
from logs import api as logs  # noqa: E402

LOG_LINE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z ")   # a log entry; older logs may hold the
                                                                    # extra lines of a multi-line error: skipped
LIMIT = 1000                                           # the first load of a tab, and each Show older
MOST = 5000                                            # the most one ask may take (?limit=)
LINES = re.compile(r"^\((\d+) lines?\):?\s*")          # "(120 lines): " after the PR, in the watcher's lines
REVIEW = " · review: "                                 # what the watcher decided, at the end of a line


def event(line, repos):
    """One events.log line as the Logs sheet's row (repos: {name: its entry in config.json}): {at, repo, number, url, kind (core/log.py describe's: new, push,
    reply, resolved, update, failed, …), text (the event: "new PR by lena · Move the footer"), details (["120
    lines", "review: auto"])}."""
    at, _, text = line.partition(" ")
    found = log.PR_LINE.match(text)
    first = text.split(" ", 1)[0]
    repo = found.group("name") if found else first if first in repos and " " in text else None
    rest = text[found.end():] if found else text[len(repo):] if repo else text
    details = []
    size = LINES.match(rest.strip())
    rest = rest.strip()[size.end():] if size else rest.lstrip(":").strip()
    if size:
        details.append(size.group(1) + (" line" if size.group(1) == "1" else " lines"))
    if REVIEW in rest:
        rest, decision = rest.rsplit(REVIEW, 1)
        details.append("review: " + decision)
    if rest.startswith("new PR by ") and ": " in rest:  # "new PR by lena: Move the footer"
        rest = " · ".join(rest.split(": ", 1))
    number = int(found.group("number")) if found else None
    return {"at": at, "repo": repo, "number": number,
            "url": github.pr_url(repos[repo], number) if repo in repos and number else None,
            "kind": log.describe(text, "event")["kind"], "text": rest.replace(" -> ", " → "), "details": details}


def occurrence(line, repos):
    """One errors-history.log line: {at, id, source, severity, repo, message, detail}; None when it is not one."""
    try:
        found = json.loads(line)
    except ValueError:
        return None
    if not isinstance(found, dict) or not isinstance(found.get("at"), str):
        return None
    return {key: found.get(key) for key in errors_api.HISTORY_FIELDS}


# name: (its file in the state folder, a line that may be an entry, the entry it makes or None)
LOGS = {"events": ("events.log", LOG_LINE.match, event),
        "errors": (errors_api.HISTORY_FILE, lambda line: line.startswith("{"), occurrence)}


def archived(state_dir, file, may, days, today, before):
    """The (n, line) of the entries in the last `days` archived days of `file`, oldest first; n counts back from 0
    (the last is -1). With `before`: only the ones before it."""
    past = [line for line in logs.read_past(state_dir, file, days, today) if may(line)]
    return [(n, line) for n, line in enumerate(past, -len(past)) if before is None or n < before]


def entries(state_dir, repos, name, after=None, before=None, limit=LIMIT, days=0, today=None):
    """One log's entries, oldest first. repos: {name: its entry in config.json}. Only whole lines: one being written
    counts at the next ask. No after/before: the last `limit` (with total, the entries found); after: the
    ones written since the answer that said that end; before: the last `limit` before entry n. When today's file
    does not fill `limit`, the last `days` archived days come in front (`today`: the date). A file shorter than
    `after` was started again (or moved aside): everything, with "reset"."""
    file, may, make = LOGS[name]
    path = os.path.join(state_dir, file)
    answer = {"name": name, "file": file, "path": path, "lines": [], "end": 0, "older": False}
    try:
        with open(path, "rb") as log:
            size = log.seek(0, os.SEEK_END)
            if after is not None and after > size:
                after, answer["reset"] = None, True
            start = after or 0
            log.seek(start)
            data = log.read(max(0, (size if before is None else min(before, size)) - start))
    except OSError:                                   # not written yet (or just moved): the archived days may be there
        if after is not None:
            return dict(answer, total=0)
        data, start = b"", 0
    whole = data[:data.rfind(b"\n") + 1]
    found, offset = [], start
    for raw in whole.splitlines(keepends=True):
        line = raw.decode("utf-8", "replace").rstrip("\n")
        if may(line):
            found.append((offset, line))
        offset += len(raw)
    answer["end"] = start + len(whole)
    if after is None:
        if len(found) <= limit:
            found = archived(state_dir, file, may, days, today, before) + found
        if before is None:
            answer["total"] = len(found)
        if len(found) > limit:
            found, answer["older"] = found[-limit:], True
    elif len(found) > limit:                          # a burst: the rest at the next ask
        answer["end"] = found[limit][0]
        found = found[:limit]
    for n, line in found:
        made = make(line, repos)
        if made:
            answer["lines"].append(dict(made, n=n))
    return answer


def answer(query, state_dir, config):
    """GET /api/logs ?name=events|errors[&after=<end>|&before=<n>][&limit=1000] -> (status, answer)."""
    name = query.get("name", [""])[0]
    try:
        where = {key: int(query[key][0]) for key in ("after", "before") if query.get(key, [""])[0]}
        limit = min(max(int(query.get("limit", [LIMIT])[0]), 1), MOST)
    except ValueError:
        name = None
    if name not in LOGS or len(where) > 1 or where.get("after", 0) < 0:
        return 400, {"error": "which log? name=events or errors, and after or before as a number"}
    return 200, entries(state_dir, {repo["name"]: repo for repo in config["repos"]}, name, limit=limit,
                        days=config["keep_logs_days"], today=clock.clock().astimezone().date(), **where)


def path_of(state_dir, name):
    """The file of the log `name` (Show the file in Finder), or None for a name that is not one."""
    return os.path.join(state_dir, LOGS[name][0]) if name in LOGS else None
