"""When an error is announced: the first time in each stretch, "still failing" every errors.still_failing_minutes,
"works again" once it stayed fixed; one notification for errors with one cause. Rules only: model.py sends them."""
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import parse_stamp, when  # noqa: E402
from core.github import GH_COMMAND, failure_kind  # noqa: E402
from errors import records  # noqa: E402

NOTICE_SEVERITIES = ("error", "critical")              # a warning or an info shows only in the Errors panel
SAME_CAUSE = timedelta(minutes=10)                     # errors with one cause announced this close: one notification
STAYS_FIXED = timedelta(minutes=10)                    # an announced error fixed this long is announced as working
                                                       # again; one back before that goes on in the same stretch
DEFAULTS = {"still_failing_minutes": 30}               # config.json's "errors": an error that goes on notifies again
                                                       # this often (0: never)


def fixing(record, at):
    """True while an announced error works again but has not stayed so STAYS_FIXED: "works again" is not said
    yet, and if it happens again now, that is the same stretch (no new "failed", "still failing" keeps its time)."""
    return record.get("notice") in ("failing", "still") and bool(record.get("recoveredAt")) \
        and parse_stamp(at) - parse_stamp(record["recoveredAt"]) < STAYS_FIXED


def still_failing_minutes(config):
    try:
        return max(0, int(config["errors"]["still_failing_minutes"]))
    except (KeyError, TypeError, ValueError):
        return DEFAULTS["still_failing_minutes"]


def next_notice(record, at, config):
    """What to announce about a record just counted: "failing" (not announced yet in this stretch), "still" (still
    failing still_failing_minutes after the last announcement; not once acknowledged: you know), or None. Only an
    error or critical one."""
    if record.get("severity") not in NOTICE_SEVERITIES:
        return None
    if record.get("notice") in (None, "recovered") or not record.get("noticeAt"):
        if "notice" not in record and record.get("acknowledged"):   # from before notifications, acknowledged: you know
            return None
        return "failing"
    every = still_failing_minutes(config)
    if record.get("acknowledged") or not every:
        return None
    return "still" if parse_stamp(at) - parse_stamp(record["noticeAt"]) >= timedelta(minutes=every) else None


def cause(record):
    """What errors must share to be one notification: gh logged out on a host, or GitHub down (their fix hint names
    the host); else the same failure in another step or repo, whatever gh command met it ("web watch failed: gh pr
    list: X", "web: GitHub read failed: gh api repos/acme/web: X"). A fix hint that fits any error ("It is tried
    again at the next check.") joins nothing."""
    message = record.get("message") or ""
    if failure_kind(message) in ("auth", "down", "offline") and record.get("fixHint"):
        return record["fixHint"]
    return records.error_key("", GH_COMMAND.sub("", message.split(" failed: ", 1)[-1]))


def same_cause(found, record):
    """True when another error with the same cause and severity got the same announcement in the last 10 minutes:
    gh logged out fails every repo's steps at once, and one notification says it. The record still keeps its
    announcement (the dashboard's toast counts them all)."""
    same = (cause(record), record.get("severity"), record.get("notice"))
    at = parse_stamp(record["noticeAt"])
    return any(other is not record and other.get("noticeAt")
               and (cause(other), other.get("severity"), other.get("notice")) == same
               and abs(at - parse_stamp(other["noticeAt"])) <= SAME_CAUSE for other in found)


def notice_text(record):
    """(text, subtitle) of a record's announcement: the notification and the dashboard's toast."""
    name, message = record.get("severity", "error").capitalize(), record["message"]
    if record.get("notice") == "recovered":                 # "web watch failed: HTTP 500" -> "web watch works again"
        failed = message.split(" failed", 1)[0] if " failed" in message else None
        return (f"{failed} works again" if failed else f"Fixed: {message}"), f"Recovered · {record['source']}"
    if record.get("notice") == "still":                     # its time as said when it is sent (noticeAt)
        since = when(record.get("failingSince") or record["firstSeen"], parse_stamp(record["noticeAt"]))
        return f"Still failing since {since}: {message}", f"{name} · {record['source']}"
    return message, f"{name} · {record['source']}"


def notices(state_dir, since):
    """The announcements made since `since` (a stamp), oldest first: the dashboard's toasts."""
    found = [record for record in records.read_errors(state_dir) if (record.get("noticeAt") or "") > since]
    return [{"id": record["id"], "notice": record["notice"], "at": record["noticeAt"],
             "severity": record.get("severity"), "text": notice_text(record)[0]}
            for record in sorted(found, key=lambda record: record["noticeAt"])]
