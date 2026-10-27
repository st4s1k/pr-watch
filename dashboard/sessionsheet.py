"""The Sessions sheet: every Claude session PR Watch started, live or ended (bin/reviews/history.py's sessions.log),
and any rogue one (bin/rogue.py), one row each, live first, then the ended ones, newest first. Each row: its PR, its
job, its head, started, ended and why, its state now (running; idle and open for questions until 18:27, or until it
answers your session while it owes one an answer; ended), its model (bin/reviews/models.py), its actions and its use of
your Claude usage (units, from its own session file: core/sessionfile.py), and the buttons that apply: Open terminal,
Stop or End session, Export (the page's own), End it on a red row. Also the count on the Sessions button and the
menu-bar panel (badge()), and Export (export()).
"""
import os
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
import background  # noqa: E402
import devstart  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from sessions import api as names  # noqa: E402
import rogue  # noqa: E402
import sessionend  # noqa: E402
from core import sessionfile, tmux  # noqa: E402
from thread import api as thread  # noqa: E402
from activity.api import sessionlog  # noqa: E402

PER_PAGE = 50


def plus(text, minutes):
    try:
        return (prwatch.parse_stamp(text) + timedelta(minutes=int(minutes))).strftime(prwatch.STAMP)
    except (TypeError, ValueError):
        return None


def opened(said):
    """An idle window's row from sessionend.closing(): its time open for questions ends at `until`, or it owes your
    session an answer (owes: it stays until it answers, no time)."""
    return {"state": "open", "until": said["closesAt"], "owes": bool(said.get("owes"))}


def live_state(config, row, found):
    """({state, until, owes}, its record's kind) of a session the log has not ended: "running", "open" (opened()), or
    "ended" when no record holds it any more; "running" while its ender (bin/reviews/history.py) has not ended it."""
    if row.get("ender"):
        return {"state": "running"}, None
    name, session = row["tmux"], row.get("session")
    record = found["sessions"].get(name)
    if record and record.get("session") == session:
        if not record.get("passEndedAt"):
            return {"state": "running"}, "sessions"
        try:
            said = sessionend.pass_closing(config, record)
        except (KeyError, TypeError, ValueError):         # a record written by hand: no time
            said = {"closesAt": None}
        return opened(said), "sessions"
    record = found["reopened"].get(name)
    if record and record.get("session") == session:
        stay = background.minutes(config, "stay_open_minutes") or prwatch.AUTO_DEFAULTS["stay_open_minutes"]
        return opened(sessionend.closing(config, record, plus(record.get("lastInput") or record.get("openedAt"), stay))), \
            "reopened"
    return {"state": "ended"}, None


def buttons(row, kind, exportable, found):
    """What a row's buttons do: term (Open terminal), end ("review-stop" or "review-close", the card's own), export,
    endIt (a red row's). The card's buttons act on its PR's pass first: a reopened window gets none while a pass of
    its PR is held (they would open or end that pass)."""
    live = row["state"] != "ended" and not row["rogue"] and bool(row.get("repo") and row.get("pr"))
    if kind == "reopened" and background.session_name(row["repo"], row["pr"]) in found["sessions"]:
        live = False
    end = "" if not live else "review-stop" if row["state"] == "running" else "review-close"
    if kind == "reopened" and row["tmux"] != reviews.reopened_name(row["repo"], row["pr"]):
        end = ""
    return {"term": live, "end": end, "export": (row.get("repo"), row.get("pr"), row.get("session")) in exportable,
            "endIt": bool(row["rogue"])}


def from_book(config, found, exportable, flagged):
    """The rows of the sessions sessions.log knows, with their state now (found: the records, and what runs);
    flagged: the rogue ones by window, each taken by its row."""
    rows = []
    for row in reviews.session_book(config):
        row, kind = dict(row, state="ended", rogue="", until=None, owes=False, own="", pid=None,
                         model=reviews.model_word(row)), None   # its model in words: "Sonnet", "Opus · high effort"
        if not row["endedAt"]:
            state, kind = live_state(config, row, found)
            row.update(state)
            if not kind and not row.get("ender"):
                row["why"] = reviews.NO_LONGER_HELD
            mark = flagged.pop(row["tmux"], None) if kind else None
            if mark:
                row["rogue"] = mark["why"]
                if mark["why"] == reviews.WINDOW_GONE:
                    row.update(state="ended", why=reviews.WINDOW_GONE)
            record = found[kind].get(row["tmux"]) or {} if kind else {}
            row.update(head=record.get("head") or row["head"], mine=bool(record.get("private")))
        row["can"] = buttons(row, kind, exportable, found)
        rows.append(row)
    return rows


def from_scan(config, flagged, found):
    """The rogue sessions no row took, and PR Watch's own parts (found: rogue.scan(), None when tmux cannot tell),
    as rows; a window's repo, PR and job from its name (bin/sessions/)."""
    rows, repos = [], [one["name"] for one in config.get("repos") or []]
    for mark in flagged.values():
        named = names.read(mark.get("tmux"), repos) or {}
        rows.append({"tmux": mark.get("tmux"), "pid": mark.get("pid"), "session": mark.get("session"),
                     "repo": mark.get("repo") or named.get("repo"),
                     "pr": mark.get("pr") or named.get("pr"), "job": named.get("job") or "",
                     "head": None, "startedAt": mark.get("since"), "endedAt": None, "why": "", "detail": "",
                     "state": "ended" if mark["why"] == reviews.WINDOW_GONE else "running", "until": None,
                     "rogue": mark["why"], "own": "",
                     "can": {"term": False, "end": "", "export": False, "endIt": True}})
    for part in rogue.own(found) if found else []:
        rows.append({"tmux": part.get("tmux"), "pid": part.get("pid"), "session": None, "repo": None, "pr": None,
                     "job": "", "head": None, "startedAt": part.get("since"), "endedAt": None, "why": "",
                     "detail": "", "state": "running", "until": None, "rogue": "",
                     "own": part["own"], "can": {"term": False, "end": "", "export": False, "endIt": False}})
    return rows


def from_starts(config):
    """The fix and ticket sessions Auto-fix started whose window runs, as live rows (sessions.log knows reviews only):
    Open terminal reaches them as the card's does (the row's "dev")."""
    rows = []
    for ticket, kept in devstart.read(config).items():
        repo_name, number = thread.pr_of(kept.get("pr"))
        if health.live(kept) is False or not repo_name or not tmux.alive(kept.get("tmux") or ""):
            continue
        rows.append({"tmux": kept["tmux"], "pid": None, "session": kept.get("session"), "repo": repo_name, "pr": number,
                     "job": "fix session", "head": None, "startedAt": kept.get("at"), "endedAt": None, "why": "",
                     "detail": f"{kept.get('name') or ticket}, started by Auto-fix", "state": "running", "until": None,
                     "rogue": "", "own": "", "dev": True,
                     "can": {"term": True, "end": "", "export": False, "endIt": False}})
    return rows


def exportable_of(config):
    """(repo, PR, session) of every session Export can save (past.json keeps a PR's latest passes)."""
    return {(record.get("repo"), record.get("pr"), record.get("session"))
            for kept in background.load(background.home(config, "past.json"), {}).values() if isinstance(kept, list)
            for record in kept if isinstance(record, dict)}


def ordered(rows):
    """Live first (a red row too), PR Watch's own parts after them, then the ended ones; each newest first."""
    def group(row):
        return 0 if row["rogue"] or (row["state"] != "ended" and not row["own"]) else 1 if row["own"] else 2
    newest = sorted(rows, key=lambda row: row.get("endedAt") or row.get("startedAt") or "", reverse=True)
    return sorted(newest, key=group)


def rows_of(config, now, found):
    """Every row, in order (ordered()); found: rogue.scan(), None when tmux cannot tell (no rogue row then)."""
    flagged = {mark.get("tmux") or f"pid {mark['pid']}": mark for mark in rogue.rogues(config, found, now)} \
        if found else {}
    rows = from_book(config, found or rogue.records(config), exportable_of(config), flagged)
    return ordered(rows + from_scan(config, flagged, found) + from_starts(config))


def tallied(row):
    """Its actions and units from its own session file (None when Claude Code no longer has it)."""
    done = sessionfile.tally(health.transcript(row["session"])) if row.get("session") else None
    return dict(row, actions=(done or {}).get("actions"), units=(done or {}).get("units"))


def answer(config, page="1", now=None):
    """GET /api/sessions: {"rows" (one page), "page", "pages", "total", "live", "rogue", "path" (sessions.log)}."""
    now = now or prwatch.clock()
    rows = rows_of(config, now, rogue.scan(config, now))
    pages = max(1, -(-len(rows) // PER_PAGE))
    at = min(max(1, int(page) if str(page).isdigit() else 1), pages)
    return {"rows": [tallied(row) for row in rows[(at - 1) * PER_PAGE:at * PER_PAGE]], "page": at, "pages": pages,
            "total": len(rows), "live": sum(1 for row in rows if row["state"] != "ended" and not row["own"]),
            "rogue": sum(1 for row in rows if row["rogue"]), "path": reviews.history_path(config)}


def badge(config):
    """The Sessions button's and the panel's count, from the files alone (no tmux, no ps): {"live": the sessions PR
    Watch holds now, "rogue": the rogue ones the last check found}."""
    held = [name for kept in ("sessions", "reopened") for name, record
            in background.load(background.home(config, f"{kept}.json"), {}).items()
            if isinstance(record, dict) and not name.endswith(".next")]
    return {"live": len(held), "rogue": rogue.count(config)}


def end_it(config, request):
    """End it on a red row: (ok, message)."""
    tmux, pid = request.get("tmux"), request.get("pid")
    if not (isinstance(tmux, str) and tmux) and not (isinstance(pid, int) and pid > 0):
        return False, "Which session? tmux: its window's name, or pid: its process."
    return rogue.end_it(config, window=tmux if isinstance(tmux, str) else None,
                        pid=pid if isinstance(pid, int) else None)


def export(config, request, head_now):
    """Export: a review session's log as Markdown (bin/activity/sessionlog.py), shown in Finder. head_now(repo, PR): the head
    the last check read. Returns (HTTP status, answer)."""
    repo, number = str(request.get("repo") or ""), request.get("pr")
    try:
        number = int(number)
    except (TypeError, ValueError):
        return 400, {"ok": False, "message": "which PR?"}
    kept = background.load(background.home(config, "past.json"), {}).get(f"{repo}#{number}") or []
    record = next((one for one in reversed(kept) if isinstance(one, dict)
                   and (not request.get("session") or one.get("session") == request.get("session"))), None)
    log = health.transcript(record["session"]) if record and record.get("session") else None
    if not log:
        return 404, {"ok": False, "message": f"{repo} #{number}: nothing to export: "
                     + ("Claude Code no longer has its session" if record else "no review session was recorded")}
    entry = next((one for one in config["repos"] if one["name"] == repo), None)
    try:
        path = sessionlog.export(config, record, log, url=prwatch.pr_url(entry, number) if entry else None,
                                 head_now=head_now(repo, number))
    except Exception as failure:
        prwatch.report("terminal", "error", f"{repo} #{number}: the export failed: {failure}", traceback.format_exc(),
                       state_dir=config["state_dir"])
        return 500, {"ok": False, "message": f"The export failed: {prwatch.one_line(failure, 200)}"}
    shown = prwatch.outside(["open", "-R", path], timeout=30).returncode == 0
    return 200, {"ok": True, "path": path, "message": f"Saved {os.path.basename(path)}"
                 + (", shown in Finder" if shown else f" in {os.path.dirname(path)}")}
