"""pr-watch-ctl.sh's errors, errors-ack and report: the records of <state_dir>/errors.log for a terminal, scripts and
sessions, read, acknowledged and written on the host as the dashboard's Errors panel does (records; model's acknowledge
and the host's report, under errors.log's lock). Its command line is bin/errorsctl.py, which gives the app's Top.
    list [--all] [--json]   the open records (neither acknowledged nor working again; --all: every one), newest first,
                            each as records.error_text says it, "no errors" when none; --json: one JSON list of them
                            with FIELDS, [] when none
    ack <id>... | --all     acknowledges those records (--all: every one not acknowledged yet) and prints how many (0
                            when none matched: an id that is not there is no error)
    report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]
                            a PR Watch problem its caller noticed: one warning record, "reported by <caller()>", never
                            a notification by itself (the same text again counts up); --pr: about that PR, linked to
                            it; prints the record's id, then the host's report.filed point has it (a private
                            review's goes to its ticket's session: bin/reporttell.py)
Anything else: its usage, exit 2.
Why: the maintainer, "so pr-watch-ctl.sh then? for the error ack", then "yes": the errors listed and acknowledged
without the dashboard; and, of report, "ok" to: sessions bring the content, PR Watch owns how it travels."""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Callable, Dict, List, Mapping, Optional, Protocol, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402
from core.host import Host  # noqa: E402
from errors import model, records  # noqa: E402

USAGE = "usage: pr-watch-ctl.sh errors [--all] [--json] | errors-ack <id>... | --all"
REPORT_USAGE = 'usage: pr-watch-ctl.sh report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]'
NOBODY = "a terminal"
FILED = "report.filed"                                 # the host's point: a feature carries the report on (none here)
# --json's fields, as errors.log keeps them: what a script reads, so a field is added here, never renamed or removed
FIELDS = ("id", "severity", "source", "message", "detail", "fixHint", "link", "firstSeen", "failingSince", "lastSeen",
          "recoveredAt", "count", "acknowledged", "acknowledgedAt")


class Top(Protocol):
    """What the commands need of the rest of PR Watch that the host does not give. The app's is bin/errorsctl.py, a
    module with these functions; a test gives its own."""

    def load(self) -> Dict[str, Any]:
        """config.json read and filled in; it stops PR Watch's command when there is none."""
        ...

    def find_repo(self, config: Dict[str, Any], key: str) -> Dict[str, Any]:
        """A repo of the config by its short name or owner/repo; it stops the command, naming the known ones, when
        there is none."""
        ...

    def named(self, session_id: Optional[str]) -> str:
        """The name Claude Code's list gives the session with this id, "" when none."""
        ...


# who runs report, the first that names it: a session pr-watch started (its tmux session), a Claude Code session (its
# name in Claude Code's list); else NOBODY. Nothing here names a caller of its own
CALLERS: Tuple[Callable[[Mapping[str, str], Top], Optional[str]], ...] = (
    lambda environ, top: environ.get("PR_WATCH_BACKGROUND"),
    lambda environ, top: top.named(environ.get("CLAUDE_CODE_SESSION_ID")))


def listed(state_dir: str, every: bool = False) -> List[Dict[str, Any]]:
    """The records newest first: the open ones (not records.resolved), or every one."""
    return [record for record in reversed(records.read_errors(state_dir)) if every or not records.resolved(record)]


def as_json(found: List[Dict[str, Any]]) -> str:
    """One JSON list, each record with every one of FIELDS (null when it has none)."""
    return json.dumps([{field: record.get(field) for field in FIELDS} for record in found])


def as_text(found: List[Dict[str, Any]]) -> str:
    return "\n\n".join(records.error_text(record) for record in found) or "no errors"


def caller(top: Top, environ: Optional[Mapping[str, str]] = None) -> str:
    """Who runs the command, as CALLERS find it in its environment."""
    environ = os.environ if environ is None else environ
    return next((name for name in (find(environ, top) for find in CALLERS) if name), NOBODY)


def show(host: Host, top: Top, config: Dict[str, Any], options: List[str]) -> bool:
    """errors [--all] [--json]. False: options it does not take."""
    if not set(options) <= {"--all", "--json"}:
        return False
    found = listed(config["state_dir"], "--all" in options)
    print(as_json(found) if "--json" in options else as_text(found))
    return True


def ack(host: Host, top: Top, config: Dict[str, Any], options: List[str]) -> bool:
    """errors-ack <id>... | --all. False: no ids, or an option beside them."""
    if options != ["--all"] and (not options or any(option.startswith("-") for option in options)):
        return False
    print(model.acknowledge(host, config["state_dir"], None if options == ["--all"] else set(options)))
    return True


def report_words(options: List[str]) -> Optional[Dict[str, Any]]:
    """report's {"text", "pr": (repo, number), "detail"} from its arguments, or None when they are not its own: no
    text, two, an option it does not take or one given twice."""
    words: Dict[str, Any] = {}
    rest = list(options)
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


def report(host: Host, top: Top, config: Dict[str, Any], options: List[str]) -> bool:
    """report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]. False: arguments it does not take; an
    unknown repo says the known ones (exit 1), a record errors.log could not take says so (exit 1)."""
    words = report_words(options)
    if words is None:
        return False
    message, repo, link = words["text"], None, None
    if "pr" in words:
        entry, number = top.find_repo(config, words["pr"][0]), words["pr"][1]
        message, repo, link = f"{entry['name']} PR {number}: {message}", entry["name"], github.pr_url(entry, number)
    record = host.report(f"reported by {caller(top)}", "warning", message, detail=words.get("detail"), link=link,
                         repo=repo, state_dir=config["state_dir"], quiet=True)
    if not record:
        sys.exit("pr-watch: errors.log could not take the report")
    print(record["id"])
    host.fire(FILED, config, record, words["text"], os.environ.get("PR_WATCH_BACKGROUND") or "")
    return True


COMMANDS = {"list": (show, USAGE), "ack": (ack, USAGE), "report": (report, REPORT_USAGE)}


def main(host: Host, top: Top, argv: List[str]) -> None:
    """Runs the command argv names on `host`; its usage and exit 2 for any other words. The config is read only
    for a command it has."""
    run, usage = COMMANDS.get(argv[0] if argv else "", (None, USAGE))
    if not run or not run(host, top, top.load(), argv[1:]):
        print(usage, file=sys.stderr)
        sys.exit(2)
