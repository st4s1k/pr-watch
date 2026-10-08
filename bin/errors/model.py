"""The error model: report() and recovered() keep errors.log's records (records.py), an error worth it is announced
through the host's notify (the rules: announcing.py). Every function takes the host it was registered with (api.py):
its clock, its config and its notifications, so a feature's tests run it on the test kit."""
import contextlib
import hashlib
import os
import re
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import STAMP, parse_stamp  # noqa: E402
from core.log import one_line  # noqa: E402
from errors import announcing, history, records  # noqa: E402

REOPEN_AFTER = timedelta(hours=1)                      # an acknowledged error this long gone comes back when it recurs
                                                       # (unless its caller says when it works again: recovered())
DETAIL_MAX = 4000
UNWRITTEN = {}                                         # error key -> its last announcement, for a critical error of
                                                       # the health check errors.log could not take (this process)
# The plist's guard (launchd/pr-watch.plist.template) writes this record itself when the scripts are gone (the app in the
# Trash): no Python of pr-watch is left to run. Its key and id are report()'s for it (tests/test_install.py checks).
SCRIPTS_GONE = "The watcher stopped: its scripts are gone (was PR Watch moved to the Trash without Uninstall?)"
SCRIPTS_GONE_MARK = ".scripts-gone"


def report(host, source, severity, message, detail=None, fix_hint=None, link=None, state_dir=None, at=None,
           repo=None, recovers=False, quiet=False, group=None):
    """Records one error in <state_dir>/errors.log (the dashboard's Errors panel) and returns its record, or None
    when it could not be written. Never raises: a failure to report must not stop what failed.

    One record per distinct error (error_key: the source, the repo, and the message without its numbers, ids and
    times): a repeat counts up, moves lastSeen and keeps the newest message, detail, fix hint and link. source: the
    part that failed ("watcher", "dashboard", "updates", "reference repos", "settings", "background job", "setup",
    "team presets", "background reviews", "review passes", "health", "release", "desktop app"); severity: info,
    warning, error or critical; repo: the name of the repo it is about, if any. Tokens and passwords are blanked out
    first. The record returned has "new": True for an error not seen before, or one that happens again after it
    stopped. Such a comeback is no longer acknowledged, unless it was announced and is back before it stayed fixed
    STAYS_FIXED (fixing: the same stretch). It stopped when recovered() was called for it; or, when the caller never
    calls recovered() (recovers=False), when an hour went by without it. recovers=True: only recovered() says so, as
    a check every hour or a Mac asleep is not a stop.

    An error or critical one is also announced (next_notice): a notification the first time in each stretch, and
    "still failing" every errors.still_failing_minutes while it goes on; announce_recovered() says it works again
    once it stayed fixed STAYS_FIXED, so an error that comes and goes stays one stretch. The record keeps the last
    announcement (notice, noticeAt), written under the same lock as the count, so the watcher and the dashboard
    never announce one event twice; the dashboard shows it as a toast too. A critical error of the health check
    that errors.log cannot take is announced all the same (unwritten). quiet=True: recorded, not announced (an
    automatic update that failed is tried again by itself 30 min later, without a notification).

    group: one record for one failure met in several places (network_failure: "offline:<host>"), whatever the
    message: `repo` then names the place, and the record lists the places of this stretch after its message.

    Each occurrence also goes, one line, to errors-history.log (history.py): the Logs sheet's Errors tab."""
    try:
        at = at or host.clock().strftime(STAMP)
        config = host.config()
        state_dir = state_dir or config["state_dir"]
        message = one_line(records.redact(str(message or "(no message)")))
        detail = records.redact(str(detail)).strip() if detail else None
        if detail and len(detail) > DETAIL_MAX:
            detail = "…" + detail[-DETAIL_MAX:]              # a traceback ends with what matters
        key = records.group_key(source, group) if group else records.error_key(source, message, repo)
        ident = hashlib.sha1(key.encode()).hexdigest()[:12]
        fields = {"severity": severity if severity in records.SEVERITIES else "error", "message": message,
                  "detail": detail, "fixHint": one_line(records.redact(fix_hint)) if fix_hint else None,
                  "lastSeen": at,
                  "link": records.redact(link) if isinstance(link, str) and re.match(r"https?://", link) else None}

        def add(kept):
            history.append(state_dir, dict(fields, at=at, id=ident, source=source, repo=repo))   # under its lock
            record = next((found for found in kept if found.get("key") == key), None)
            if record is None:
                record = {"id": ident, "key": key, "source": source,
                          "count": 0, "firstSeen": at, "acknowledged": False, "acknowledgedAt": None}
                kept.append(record)
                new = True
            else:                                       # it stopped: recovered since, or quiet for an hour
                new = (record.get("recoveredAt") or "") >= record["lastSeen"] \
                    or not recovers and parse_stamp(at) - parse_stamp(record["lastSeen"]) > REOPEN_AFTER
            if new and not announcing.fixing(record, at):  # a new stretch: announced afresh, and no longer acknowledged
                record.update(acknowledged=False, acknowledgedAt=None, notice=None, noticeAt=None, failingSince=at,
                              places=[])
            record.update(fields, count=int(record.get("count") or 0) + 1, recoveredAt=None)
            if group:
                places = record.get("places")
                places = [place for place in places if isinstance(place, str)] if isinstance(places, list) else []
                record["places"] = places + [repo] if repo and repo not in places else places
                if record["places"]:
                    record["message"] = f"{message} ({', '.join(record['places'])})"
            notice = None if quiet else announcing.next_notice(record, at, config)
            if notice:
                record.update(notice=notice, noticeAt=at)
            return dict(record, new=new, announce=bool(notice) and not announcing.same_cause(kept, record))
        try:
            record = records.change_errors(state_dir, add)
        except OSError:                                 # errors.log cannot be written: read-only folder, full disk
            return unwritten(host, key, source, fields, at, state_dir, config)
        if record and record["announce"]:
            announce(host, record, state_dir, config)
        return record
    except Exception:                                   # reporting never breaks the caller
        return None


def recovered(host, source, message, state_dir=None, at=None, repo=None, prefix=False, but=None, group=None):
    """The error `message` of `source` (about `repo`) works again (the watcher saw that step run fine): its record
    says since when, and once acknowledged it comes back the next time it happens. prefix=True: every error of
    `source` whose message starts with `message`, but the one whose message is `but` (a part that fails in another
    way now). group: the record of that group (report), whatever the message. One that was announced is announced
    again once it stays fixed (announce_recovered). Never raises."""
    key = records.group_key(source, group) if group else \
        records.error_key(source, one_line(records.redact(str(message))), repo)
    other = records.error_key(source, one_line(records.redact(str(but))), repo) if but else None

    def matches(found):
        return (found.startswith(key) if prefix else found == key) and found != other

    def mark(kept):
        moment = at or host.clock().strftime(STAMP)
        for record in kept:
            if matches(record.get("key") or "") and not record.get("recoveredAt"):
                record["recoveredAt"] = moment
    try:
        for found in [found for found in UNWRITTEN if matches(found)]:
            del UNWRITTEN[found]
        state_dir = state_dir or host.config()["state_dir"]
        if any(matches(record.get("key") or "") and not record.get("recoveredAt")
               for record in records.read_errors(state_dir)):   # nothing to mark: no lock, no write
            records.change_errors(state_dir, mark)
    except Exception:                                   # reporting never breaks the caller
        pass


def recovered_if(host, state_dir, wanted, at=None):
    """Every open record that wanted(record) picks works again, as recovered() marks one: picked by what it says, not
    by its key (the network pause closes the failures the drop left). Never raises."""
    moment = at or host.clock().strftime(STAMP)

    def mark(kept):
        for record in kept:
            if not record.get("recoveredAt") and wanted(record):
                record["recoveredAt"] = moment
    try:
        if any(not record.get("recoveredAt") and wanted(record) for record in records.read_errors(state_dir)):
            records.change_errors(state_dir, mark)
    except Exception:                                   # reporting never breaks the caller
        pass


def announce_recovered(host, state_dir=None, at=None):
    """Announces "works again" for each announced error that stayed fixed STAYS_FIXED since recovered() said so.
    The watcher's check (the host's check point) and the dashboard's health check every 5 min call it. Never
    raises."""
    at = at or host.clock().strftime(STAMP)

    def fixed(record):
        return record.get("notice") in ("failing", "still") and bool(record.get("recoveredAt")) \
            and not announcing.fixing(record, at)

    def mark(kept):
        told = []
        for record in kept:
            if fixed(record):
                record.update(notice="recovered", noticeAt=at)
                if not announcing.same_cause(kept, record):
                    told.append(dict(record))
        return told
    try:
        config = host.config()
        state_dir = state_dir or config["state_dir"]
        if any(fixed(record) for record in records.read_errors(state_dir)):   # nothing to say: no lock, no write
            for record in records.change_errors(state_dir, mark) or []:
                announce(host, record, state_dir, config)
    except Exception:                                   # reporting never breaks the caller
        pass


def unwritten(host, key, source, fields, at, state_dir, config):
    """A critical error of the health check that errors.log cannot take (the state folder read-only, the disk full)
    is announced all the same: the first time, then "still failing" as a recorded one. Its last announcement is kept
    in this process (the dashboard runs the health check every 5 min, and its State folder line names the cause);
    recovered() forgets it. Not the watcher's: each check is a new process, and would announce it again. Returns
    None: nothing is recorded."""
    if fields["severity"] != "critical" or source != "health":
        return None
    last = UNWRITTEN.get(key)
    every = announcing.still_failing_minutes(config)
    if last and not (every and parse_stamp(at) - parse_stamp(last["noticeAt"]) >= timedelta(minutes=every)):
        return None
    record = dict(fields, id=hashlib.sha1(key.encode()).hexdigest()[:12], key=key, source=source, noticeAt=at,
                  notice="still" if last else "failing", failingSince=last["failingSince"] if last else at)
    UNWRITTEN[key] = record
    announce(host, record, state_dir, config)
    return None


def announce(host, record, state_dir, config):
    """One notification for a record's announcement, by the host's rule (none while shut down; outside the working
    hours, at the announcement's time, or with the Notifications switch off, only a critical one). A newer one about
    the same error replaces the older (its group); a click opens its link."""
    text, subtitle = announcing.notice_text(record)
    host.notify(config, text, url=record.get("link"), group=f"pr-watch-error-{record['id']}", subtitle=subtitle,
                critical=record.get("severity") == "critical", state_dir=state_dir,
                at=parse_stamp(record["noticeAt"]) if record.get("noticeAt") else None)


def acknowledge(host, state_dir, ids=None, at=None):
    """Acknowledges the records with these ids (None: every open one). Returns how many it acknowledged."""
    at = at or host.clock().strftime(STAMP)

    def mark(kept):
        done = 0
        for record in kept:
            if not record.get("acknowledged") and (ids is None or record["id"] in ids):
                record.update(acknowledged=True, acknowledgedAt=at)
                done += 1
        return done
    return records.change_errors(state_dir, mark) or 0


def scripts_back(host, state_dir):
    """The watcher runs again after its guard said its scripts were gone: that record (one line per time they went,
    as the guard only appends) becomes one, marked recovered, and the guard may say it again the next time."""
    marker = os.path.join(state_dir, SCRIPTS_GONE_MARK)
    if not os.path.exists(marker):
        return
    key = records.error_key("watcher", SCRIPTS_GONE)

    def fold(kept):
        same = [record for record in kept if record.get("key") == key]
        if len(same) > 1:
            same[0].update(count=sum(int(record.get("count") or 1) for record in same), lastSeen=same[-1]["lastSeen"],
                           detail=same[-1].get("detail"), acknowledged=False, acknowledgedAt=None)
            kept[:] = [record for record in kept if record.get("key") != key or record is same[0]]
    records.change_errors(state_dir, fold)
    recovered(host, "watcher", SCRIPTS_GONE, state_dir=state_dir)
    with contextlib.suppress(OSError):
        os.remove(marker)
