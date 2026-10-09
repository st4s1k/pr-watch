"""Every Claude session PR Watch starts, live or ended: <state_dir>/sessions.log, one JSON line per start and per end
(the records in background/sessions.json and reopened.json are dropped when a window closes), kept KEPT_DAYS.

    {"at", "event": "start", "tmux", "session", "repo", "pr", "job", "head", "limit", "stay", "kind", "model",
     "effort", "ender"}                                       kind, model, effort: bin/reviewmodels.py (none before);
                                                              ender: the part that writes its end, for a session no
                                                              review record holds (bin/ticketstart.py's)
    {"at", "event": "end", "tmux", "why", "detail",          why: "finished: 2 findings", "Stop from the dashboard",
     "peakMB"}                                                "time limit", "died: exit 1", …;
                                                              peakMB: the most memory its pass took (sessionmemory)
    {"at", "event": "move", "tmux", "to"}                     its window took its channel's name (older versions)
    {"at", "event": "found", "session", "head", "found", "missed", "by"}   a private pass's reviewed head, its new
                                                              findings, and how many of them the pass before it ("by",
                                                              its session) missed (None: unknown): bin/passfound.py

book() reads it back: each start is one session, known by its window's name while it lives; an end in that name ends it,
and so does a newer start in the same name ("replaced by a newer review": start() closes a PR's older window). Each
check (rogue.check()) drops what is older than KEPT_DAYS and ends a session no record holds any more (tidy()), unless
its ender writes its end, so no row says "running" for a window long gone. Never raises: a log that cannot be written
must not stop a start or an end. A "found" line belongs to the pass of its session: its first start (a reopened one has
its id).
"""
import json
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from filelock import locked  # noqa: E402
import fullreview  # noqa: E402
import prwatch  # noqa: E402
import selfrecheck  # noqa: E402
import selfreview  # noqa: E402
import shortpass  # noqa: E402

LOG = "sessions.log"
KEPT_DAYS = 28
GONE = "its window is gone"
NO_RECORD = "PR Watch no longer held it"
PRIVATE_JOBS = {"full": "private review", "recheck": "recheck", "description": "private review of the description"}
SIGNALS = {"exited with status ": "died: exit ", "was stopped by signal ": "died: signal "}   # background.dead()'s words


def path_of(config):
    return os.path.join(config["state_dir"], LOG)


def tmux_of(record):
    """The window a record is about: a reopened one's "tmux" (its "name" is its PR's pass's), else its "name"."""
    return record.get("tmux") or record.get("name")


def job_of(config, record):
    """What a sessions.json record's session does, in words: a short pass (a conflict pass, a failing-check pass), your
    private review (a recheck after the first one, the description alone), else a review of someone else's PR (a full
    one when you asked)."""
    if shortpass.kind(record):
        return shortpass.noun(record)
    if record.get("private"):
        return PRIVATE_JOBS[selfrecheck.kind(selfreview.read(config, record.get("repo"), record.get("pr")), record)]
    return "full review" if fullreview.pressed(record) else "review"


def write(config, line, now=None):
    line, path = dict(line, at=(now or prwatch.clock()).strftime(prwatch.STAMP)), path_of(config)
    try:
        with locked(path):                             # never between tidy()'s read and its write
            with open(path, "a") as log:
                log.write(json.dumps(line, sort_keys=True) + "\n")
    except OSError:
        pass


def started(config, record, now=None, job=None, ender=None):
    """A session started in its window (record: its sessions.json or reopened.json record); job: its words, else
    job_of() the record; ender: the part that writes its end, when no such record holds it."""
    try:
        job = job or job_of(config, record)
    except Exception:                                  # a review record that cannot be read: the start is still kept
        job = "review"
    write(config, {"event": "start", "tmux": tmux_of(record), "session": record.get("session"),
                   "repo": record.get("repo"), "pr": record.get("pr"), "job": job, "head": record.get("head"),
                   "limit": record.get("limit"), "stay": record.get("stay"), "kind": record.get("kind"),
                   "model": record.get("model"), "effort": record.get("effort"), **({"ender": ender} if ender else {})},
          now)


def ended(config, record, why, now=None, detail=""):
    """The session of `record` ended (None: there was none), and why."""
    if record:
        peak = {"peakMB": record["peakMB"]} if record.get("peakMB") else {}
        write(config, {"event": "end", "tmux": tmux_of(record), "why": why, "detail": detail, **peak}, now)


def moved(config, name, to, now=None):
    write(config, {"event": "move", "tmux": name, "to": to}, now)


def found(config, session, head, new, missed, by, now=None):
    """A private pass (session) recorded its review of `head` with `new` new findings; `missed` of them the pass
    before it (by: its session) did not raise."""
    write(config, {"event": "found", "session": session, "head": head, "found": new, "missed": missed, "by": by}, now)


def died(how, server):
    """A session that ended before its pass did, from background.dead()'s words: "died: exit 1", "died: signal kill";
    GONE when no tmux server had its window."""
    if not server:
        return GONE
    return next((how.replace(said, short) for said, short in SIGNALS.items() if how and how.startswith(said)), "died")


def finished(config, record):
    """A finished pass's end: "finished: 2 findings" for a private review that recorded its own, else "finished"."""
    if not record.get("private") or shortpass.kind(record):
        return "finished"
    review = selfreview.read(config, record.get("repo"), record.get("pr")) or {}
    found = review.get("findings") if str(review.get("reviewedAt") or "") >= str(record.get("startedAt") or "~") else None
    if not isinstance(found, list):
        return "finished"
    return f"finished: {len(found) or 'no'} finding{'' if len(found) == 1 else 's'}"


def lines(config):
    """The log's lines, oldest first; one that does not parse is left out."""
    found = []
    try:
        with open(path_of(config), errors="replace") as log:
            for text in log:
                try:
                    line = json.loads(text)
                except ValueError:
                    continue
                if isinstance(line, dict) and (line.get("event") in ("start", "end", "move") and line.get("tmux")
                                               or line.get("event") == "found" and line.get("session")):
                    found.append(line)
    except OSError:
        pass
    return found


def book(config):
    """Every session the log knows, oldest first: {"tmux" (its window now), "session", "repo", "pr", "job", "head",
    "limit", "stay", "kind", "model", "effort", "ender", "startedAt", "endedAt" (None while it has no end), "why",
    "detail", "peakMB" (with its end: the most memory its pass took, or None)}, and on a pass with a "found" line
    "reviewed" (its head), "found" and "missed" (its own) and "missedLater" (what later passes found that it
    missed)."""
    sessions, open_by_tmux, passes = [], {}, {}
    for line in lines(config):
        name = line.get("tmux")
        if line["event"] == "found":
            own, earlier = passes.get(line["session"]), passes.get(line.get("by"))
            if own:
                own.update(reviewed=line.get("head"), found=line.get("found"), missed=line.get("missed"))
            if earlier and isinstance(line.get("missed"), int):
                earlier["missedLater"] = earlier.get("missedLater", 0) + line["missed"]
        elif line["event"] == "start":
            older = open_by_tmux.pop(name, None)
            if older:
                older.update(endedAt=line["at"], why=f"replaced by a newer {line.get('job') or 'session'}")
            row = {key: line.get(key) for key in ("tmux", "session", "repo", "pr", "job", "head", "limit", "stay",
                                                  "kind", "model", "effort", "ender")}
            sessions.append(dict(row, startedAt=line["at"], endedAt=None, why="", detail="", peakMB=None))
            open_by_tmux[name] = sessions[-1]
            passes.setdefault(line.get("session"), sessions[-1])   # a reopened session has its pass's id
        elif line["event"] == "move" and name in open_by_tmux and line.get("to"):
            row, older = open_by_tmux.pop(name), open_by_tmux.pop(line["to"], None)
            if older:                                  # a window gone that left its name: this one has it now
                older.update(endedAt=line["at"], why=f"replaced by a newer {row.get('job') or 'session'}")
            row["tmux"] = line["to"]
            open_by_tmux[line["to"]] = row
        elif line["event"] == "end" and name in open_by_tmux:
            open_by_tmux.pop(name).update(endedAt=line["at"], why=line.get("why") or "ended",
                                          detail=line.get("detail") or "", peakMB=line.get("peakMB"))
    return sessions


def each_once(rows):
    """The rows of `rows` (book()'s) whose session came in none before: a session reopened later has its pass's id,
    so each pass counts once."""
    seen = set()
    for row in rows:
        if row.get("session") not in seen:
            seen.add(row.get("session"))
            yield row


def held_in(books):
    """The windows the records hold: the tmux names in sessions.json and reopened.json (books: their paths); one
    being reopened (its "<name>.next") too."""
    names = set()
    for book in books:
        try:
            with open(book) as source:
                records = json.load(source)
        except (OSError, ValueError):
            records = {}
        names |= {name.removesuffix(".next") for name in records} if isinstance(records, dict) else set()
    return names


def tidy(config, now, books, how=None):
    """Each check: the lines older than KEPT_DAYS go, and a session with no end that no record holds any more gets
    one, NO_RECORD; one whose ender writes its end gets one only once its window no longer runs (how(its window): how
    it ended, "" while it runs), in case its ender does not look for a while. books: the paths of sessions.json and reopened.json,
    read and held locked (in that order, as a start, an end or a move takes them) while it decides, so no record is
    seen halfway. Returns how many it ended."""
    path, since = path_of(config), (now - timedelta(days=KEPT_DAYS)).strftime(prwatch.STAMP)
    if not os.path.exists(path):
        return 0
    try:
        with locked(path):
            every = lines(config)
            kept = [line for line in every if line["at"] >= since]
            if len(kept) != len(every):
                prwatch.write_text(path, "".join(json.dumps(line, sort_keys=True) + "\n" for line in kept))
    except OSError:
        return 0
    with locked(books[0]), locked(books[1]):
        held = held_in(books)
        loose = [row for row in book(config) if not row["endedAt"] and row["tmux"] not in held and not row["ender"]]
        for row in loose:
            ended(config, row, NO_RECORD, now)
        gone = [(row, said) for row in book(config) if not row["endedAt"] and row["ender"] and how
                and (said := how(row["tmux"]))]
        for row, said in gone:
            ended(config, row, said, now)
    return len(loose) + len(gone)
