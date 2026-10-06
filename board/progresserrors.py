"""progresserrors.py: the dev board's Errors card: each PR Watch error record the runner's triage took (run-queue.sh
errors, runner/errorstore.py), what it decided and how far that got, from the log lines progress.py already holds;
and how many were handled today and are still in progress."""
import datetime

from progressbase import now, when
import errorstore  # noqa: E402   runner/, on the path through progressbase


def local(at):
    """A record's failingSince (UTC, ...Z) as this Mac's time, in pr-watch's words (14:41, yesterday 14:41, ...)."""
    try:
        t = datetime.datetime.fromisoformat(str(at).replace("Z", "+00:00"))
    except ValueError:
        return ""
    return when(t.astimezone().replace(tzinfo=None) if t.tzinfo else t)


def errors(log):
    """(rows newest first, {handled_today, in_progress, done})."""
    rows = errorstore.listing(errorstore.load(), log)
    shown = [{"id": r["id"], "time": local(r.get("failingSince") or r.get("taken")), "severity": r.get("severity") or "",
              "source": r.get("source") or "", "message": r.get("message") or "", "link": r.get("link"),
              "outcome": r.get("outcome"), "status": r["status"], "done": r["done"]} for r in rows]
    today = f"{now:%Y-%m-%d}"
    counts = {"handled_today": sum(1 for r in rows if (r.get("outcome") or {}).get("at", "").startswith(today)),
              "in_progress": sum(1 for r in rows if not r["done"]), "done": sum(1 for r in rows if r["done"])}
    return shown, counts
