"""pr-watch-ctl.sh's errors and errors-ack: the records of <state_dir>/errors.log for a terminal and scripts, read and
acknowledged through prwatch (read_errors; acknowledge, under errors.log's lock) as the dashboard's Errors panel does.
    errorsctl.py list [--all] [--json]   the open records (neither acknowledged nor working again; --all: every one),
                                         newest first, each as prwatch.error_text says it, "no errors" when none;
                                         --json: one JSON list of them with FIELDS, [] when none
    errorsctl.py ack <id>... | --all     acknowledges those records (--all: every one not acknowledged yet) and prints
                                         how many (0 when none matched: an id that is not there is no error)
Anything else: the usage, exit 2.
Why: the maintainer, "so pr-watch-ctl.sh then? for the error ack", then "yes": the errors listed and acknowledged
without the dashboard."""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402

USAGE = "usage: pr-watch-ctl.sh errors [--all] [--json] | errors-ack <id>... | --all"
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


def show(state_dir, options):
    """errors [--all] [--json]. False: options it does not take."""
    if not set(options) <= {"--all", "--json"}:
        return False
    records = listed(state_dir, "--all" in options)
    print(as_json(records) if "--json" in options else as_text(records))
    return True


def ack(state_dir, options):
    """errors-ack <id>... | --all. False: no ids, or an option beside them."""
    if options != ["--all"] and (not options or any(option.startswith("-") for option in options)):
        return False
    print(prwatch.acknowledge(state_dir, None if options == ["--all"] else set(options)))
    return True


COMMANDS = {"list": show, "ack": ack}


def main(argv):
    run = COMMANDS.get(argv[0] if argv else None)
    if not run or not run(prwatch.load()["state_dir"], argv[1:]):
        print(USAGE, file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main(sys.argv[1:])
