"""pr-watch-ctl.sh's errors, errors-ack and report: the records of <state_dir>/errors.log for a terminal, scripts and
sessions, read, acknowledged and written through prwatch (read_errors; acknowledge and report, under errors.log's
lock) as the dashboard's Errors panel and the rest of pr-watch do.
    errorsctl.py list [--all] [--json]   the open records (neither acknowledged nor working again; --all: every one),
                                         newest first, each as prwatch.error_text says it, "no errors" when none;
                                         --json: one JSON list of them with FIELDS, [] when none
    errorsctl.py ack <id>... | --all     acknowledges those records (--all: every one not acknowledged yet) and prints
                                         how many (0 when none matched: an id that is not there is no error)
    errorsctl.py report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]
                                         a PR Watch problem its caller noticed: one warning record, "reported by
                                         <caller()>", never a notification by itself (the same text again counts
                                         up); --pr: about that PR, linked to it; prints the record's id
Anything else: its usage, exit 2.
Why: the maintainer, "so pr-watch-ctl.sh then? for the error ack", then "yes": the errors listed and acknowledged
without the dashboard; and, of report, "ok" to: sessions bring the content, PR Watch owns how it travels."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from health import api as health  # noqa: E402
import prwatch  # noqa: E402

USAGE = "usage: pr-watch-ctl.sh errors [--all] [--json] | errors-ack <id>... | --all"
REPORT_USAGE = 'usage: pr-watch-ctl.sh report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]'
# who runs report, the first that names it: a session pr-watch started (its tmux session), a Claude Code session (its
# name in Claude Code's list); else "a terminal". Nothing here names a caller of its own
CALLERS = (lambda environ: environ.get("PR_WATCH_BACKGROUND"),
           lambda environ: health.named(environ.get("CLAUDE_CODE_SESSION_ID")))
NOBODY = "a terminal"
# --json's fields, as errors.log keeps them: what a script reads, so a field is added here, never renamed or removed
FIELDS = ("id", "severity", "source", "message", "detail", "fixHint", "link", "firstSeen", "failingSince", "lastSeen",
          "recoveredAt", "count", "acknowledged", "acknowledgedAt")


def listed(state_dir, every=False):
    """The records newest first: the open ones (not prwatch.resolved), or every one."""
    return [record for record in reversed(prwatch.read_errors(state_dir)) if every or not prwatch.resolved(record)]


def as_json(records):
    """One JSON list, each record with every one of FIELDS (null when it has none)."""
    return json.dumps([{field: record.get(field) for field in FIELDS} for record in records])


def as_text(records):
    return "\n\n".join(prwatch.error_text(record) for record in records) or "no errors"


def show(config, options):
    """errors [--all] [--json]. False: options it does not take."""
    if not set(options) <= {"--all", "--json"}:
        return False
    records = listed(config["state_dir"], "--all" in options)
    print(as_json(records) if "--json" in options else as_text(records))
    return True


def ack(config, options):
    """errors-ack <id>... | --all. False: no ids, or an option beside them."""
    if options != ["--all"] and (not options or any(option.startswith("-") for option in options)):
        return False
    print(prwatch.acknowledge(config["state_dir"], None if options == ["--all"] else set(options)))
    return True


def caller(environ=None):
    """Who runs the command, as CALLERS find it in its environment."""
    environ = os.environ if environ is None else environ
    return next((name for name in (find(environ) for find in CALLERS) if name), NOBODY)


def report_words(options):
    """report's {"text", "pr": (repo, number), "detail"} from its arguments, or None when they are not its own: no
    text, two, an option it does not take or one given twice."""
    words, rest = {}, list(options)
    while rest:
        option = rest.pop(0)
        if option == "--pr" and len(rest) > 1 and rest[1].isdigit() and "pr" not in words:
            words["pr"] = (rest.pop(0), int(rest.pop(0)))
        elif option == "--detail" and rest and "detail" not in words:
            words["detail"] = rest.pop(0)
        elif option.startswith("--") or "text" in words:
            return None
        else:
            words["text"] = option
    return words if str(words.get("text") or "").strip() else None


def report(config, options):
    """report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]. False: arguments it does not take; an
    unknown repo says the known ones (exit 1), a record errors.log could not take says so (exit 1)."""
    words = report_words(options)
    if words is None:
        return False
    message, repo, link = words["text"], None, None
    if "pr" in words:
        entry, number = prwatch.find_repo(config, words["pr"][0]), words["pr"][1]
        message, repo, link = f"{entry['name']} PR {number}: {message}", entry["name"], prwatch.pr_url(entry, number)
    record = prwatch.report(f"reported by {caller()}", "warning", message, detail=words.get("detail"), link=link,
                            repo=repo, state_dir=config["state_dir"], quiet=True)
    if not record:
        sys.exit("pr-watch: errors.log could not take the report")
    print(record["id"])
    return True


COMMANDS = {"list": (show, USAGE), "ack": (ack, USAGE), "report": (report, REPORT_USAGE)}


def main(argv):
    run, usage = COMMANDS.get(argv[0] if argv else None, (None, USAGE))
    if not run or not run(prwatch.load(), argv[1:]):
        print(usage, file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main(sys.argv[1:])
