"""errors.log: one record per distinct error (DECISIONS "Every failure goes through one error model"), its keys,
the secrets blanked out before anything is written, and the file read and written whole under its lock."""
import fcntl
import json
import os
import re
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import parse_stamp  # noqa: E402

ERRORS_FILE = "errors.log"
ERRORS_MAX = 256 * 1024                                # bytes; above it the oldest records move to errors.log.1
SEVERITIES = ("info", "warning", "error", "critical")
SECRETS = (                                            # blanked out before anything is written
    (re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{16,}|github_pat_\w{20,}|xox[abpr]-[A-Za-z0-9-]{10,})"), "<secret>"),
    (re.compile(r"(?i)\b(authorization:\s*(?:token|bearer|basic)\s+)\S+"), r"\1<secret>"),
    (re.compile(r"(?i)\b(bearer\s+)[\w.~+/=-]{12,}"), r"\1<secret>"),
    (re.compile(r"(?i)(\b[a-z][a-z0-9+.-]*://)[^/\s:@]+:[^/\s@]+@"), r"\1<secret>@"),     # user:password@host
    (re.compile(r"(?i)([?&](?:t|token|access_token|key|password|secret|sig)=)[^&#\s]+"), r"\1<secret>"),
    (re.compile(r'(?i)((?:\b|_)(?:password|passwd|secret|token|api[_-]?key)"?\s*[=:]\s*"?)[^\s,;&"]+'),
     r"\1<secret>"),                                   # token: x, GH_TOKEN=x, {"token": "x"}
)
VARYING = (                                            # what changes from one time an error happens to the next
    (re.compile(r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d(?::\d\d(?:\.\d+)?)?Z?"), "<time>"),
    (re.compile(r"\b\d\d?:\d\d(?::\d\d)?\b"), "<time>"),
    (re.compile(r"(?i)\brequest[ _-]?id\b[\s:=]*[\w:-]+"), "request id <id>"),
    (re.compile(r"(?i)\b[0-9a-f]{4,}(?::[0-9a-f]{4,}){3,}\b"), "<id>"),       # GraphQL's "Please include `D2E4:…`"
    (re.compile(r"(?i)\b(?=[0-9a-f-]*\d)[0-9a-f]{7,}(?:-[0-9a-f]+)*\b"), "<id>"),       # commits, uuids
    (re.compile(r"(?<!HTTP )\b\d+\b"), "#"),             # PR numbers, counts, seconds; an HTTP status stays
)


def redact(text):
    for pattern, blank in SECRETS:
        text = pattern.sub(blank, text)
    return text


def error_key(source, message, repo=None):
    """What makes two errors the same: the source, the repo it is about (whole: svc-1 and svc-2 are two repos) and
    the message without its numbers, ids and times, so "gh api repos/acme/web/pulls/77/reviews: HTTP 502" and
    ".../pulls/81/reviews: HTTP 502" are one error."""
    text = " ".join(str(message).split())
    for pattern, same in VARYING:
        text = pattern.sub(same, text)
    return f"{source}|" + (f"{repo}|" if repo else "") + text.lower()


def group_key(source, group):
    """The key of a group's one record (report): whole, as a host's name keeps its numbers (ghe-1 and ghe-2)."""
    return f"{source}|group|{str(group).lower()}"


def errors_path(state_dir, older=False):
    return os.path.join(state_dir, ERRORS_FILE + (".1" if older else ""))


TEXTS = ("id", "key", "source", "severity", "message", "detail", "fixHint", "link", "firstSeen", "lastSeen",
         "recoveredAt", "acknowledgedAt", "notice", "noticeAt", "failingSince")   # a record's text fields (or null)


def well_formed(record):
    """A record as report() writes it: an id, a lastSeen stamp (and noticeAt, when there is one), a whole count, text
    where text belongs."""
    try:
        return isinstance(record, dict) and bool(record.get("id")) and isinstance(record.get("count", 0), int) \
            and all(isinstance(record.get(field), (str, type(None))) for field in TEXTS) \
            and bool(parse_stamp(record["lastSeen"])) \
            and (not record.get("noticeAt") or bool(parse_stamp(record["noticeAt"])))
    except (KeyError, TypeError, ValueError):
        return False


def read_errors(state_dir, older=False):
    """The records of errors.log (errors.log.1 with older=True), oldest first. A line that does not parse, or is
    not a record as report() writes it (a bad byte, a hand edit), is skipped: it never stops the panel or report()."""
    try:
        with open(errors_path(state_dir, older), errors="replace") as source:
            lines = source.readlines()
    except (OSError, ValueError):
        return []
    records = []
    for line in lines:
        try:
            record = json.loads(line)
        except ValueError:
            continue
        if well_formed(record):
            records.append(record)
    return records


def save_lines(path, records):
    """JSON lines, written whole and then put in place (a reader never sees half a file), readable by this user only."""
    fd = os.open(path + ".tmp", os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as out:
        out.writelines(json.dumps(record, sort_keys=True) + "\n" for record in records)
    os.replace(path + ".tmp", path)


def write_errors(state_dir, records):
    """errors.log, oldest first. Above ERRORS_MAX the oldest records (acknowledged ones first) go to errors.log.1,
    which they replace, until errors.log is at most half of it."""
    records = sorted(records, key=lambda record: record["lastSeen"])
    sizes = [len(json.dumps(record, sort_keys=True)) + 1 for record in records]
    if sum(sizes) > ERRORS_MAX:
        order = sorted(range(len(records)), key=lambda i: (not records[i].get("acknowledged"), records[i]["lastSeen"]))
        left, moved = sum(sizes), set()
        for i in order:
            if left <= ERRORS_MAX // 2:
                break
            moved.add(i)
            left -= sizes[i]
        save_lines(errors_path(state_dir, older=True), [record for i, record in enumerate(records) if i in moved])
        records = [record for i, record in enumerate(records) if i not in moved]
    save_lines(errors_path(state_dir), records)


def change_errors(state_dir, change):
    """change(records) on errors.log under its lock, then the records written back: two processes (the watcher and
    the dashboard) never lose each other's. Returns what change returned, or None when the state folder is gone
    (uninstall --purge: it is not made again here) or the lock stayed taken for 5 s."""
    if not state_dir or not os.path.isdir(state_dir):
        return None
    with open(errors_path(state_dir) + ".lock", "a") as lock:
        for _ in range(100):
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                time.sleep(0.05)
        else:
            return None
        records = read_errors(state_dir)
        result = change(records)
        write_errors(state_dir, records)
        return result


def resolved(record):
    """True once a record needs nothing from you: acknowledged, or working again (recovered)."""
    return bool(record.get("acknowledged") or record.get("recoveredAt"))


def errors_summary(state_dir):
    """{"open": how many records are open (not resolved), "worst": their highest severity or None}: the Errors
    badge."""
    ranks = [SEVERITIES.index(record["severity"]) if record.get("severity") in SEVERITIES else 2
             for record in read_errors(state_dir) if not resolved(record)]
    return {"open": len(ranks), "worst": SEVERITIES[max(ranks)] if ranks else None}


def error_text(record):
    """One record as plain text: Copy details on the dashboard, and `prwatch.py errors`."""
    lines = [f"[{record.get('severity')}] {record.get('source')}: {record.get('message')}",
             ("once" if record.get("count") == 1 else f"{record.get('count')} times")
             + f", first seen {record.get('firstSeen')}, last seen {record.get('lastSeen')}"
             + (f", recovered {record['recoveredAt']}" if record.get("recoveredAt") else "")
             + (f", acknowledged {record['acknowledgedAt']}" if record.get("acknowledged") else "")]
    if record.get("fixHint"):
        lines.append(f"Fix: {record['fixHint']}")
    if record.get("link"):
        lines.append(f"Link: {record['link']}")
    if record.get("detail"):
        lines += ["Detail:", record["detail"]]
    return "\n".join(lines)
