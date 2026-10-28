"""pr-watch-ctl.sh health: PR Watch answers "am I healthy?" itself, "PR Watch: green" (exit 0), or one line per problem
(exit 1); --json: the same as {"green", "problems", "at"}. The rules are bin/selfcheck/'s; this reads their facts: the
health check's lines (setup.health, the Errors panel's Health section, what it finds recorded in errors.log), health.json,
errors.log, the rogue sessions, the sessions' own lines, the move log, the state tables and the cards. The dashboard's
GET /api/health carries the same answer (answer()). A config.json that does not parse gives only its own line.
    healthctl.py [--json]"""
import json
import os
import sys
from datetime import datetime
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import clock, files, statemachine  # noqa: E402
from core.log import one_line  # noqa: E402
from devsession.api import nowlines  # noqa: E402
from errors import api as errors  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402
from selfcheck import api as selfcheck  # noqa: E402
import prwatch  # noqa: E402
import setup  # noqa: E402
import statesctl  # noqa: E402

LOG_BYTES = 2_000_000                                  # the move log's tail that is read: the rules look back a day


def log_lines(path: str) -> List[str]:
    """The last LOG_BYTES of the move log, in lines; none when there is no log."""
    try:
        with open(path, "rb") as source:
            size = source.seek(0, os.SEEK_END)
            source.seek(max(0, size - LOG_BYTES))
            return source.read().decode(errors="replace").splitlines()[1 if size > LOG_BYTES else 0:]
    except OSError:
        return []


def app_problems(config: Dict[str, Any], now: datetime) -> List[Dict[str, Any]]:
    """The app's own rules: a failing step, an error, a rogue session, a session that waits for PR Watch."""
    state, at = config["state_dir"], now.strftime(clock.STAMP)
    records, look = errors.read_errors(state), reviews.rogue_look(config)
    group = look["group"]
    record = next((one for one in records if str(one.get("key")).endswith(group) and not one.get("recoveredAt")), None)
    rows = health.sessions()
    live = None if rows is None else {row["session"] for row in rows if row["session"]}
    return (selfcheck.steps(prwatch.read_health(config)) + selfcheck.errors(records, now, group)
            + selfcheck.rogue(len(look["shown"]), look["shown"], record, look["at"] or at)
            + selfcheck.waits(nowlines.read(state), live, now))


def flow_problems(config: Dict[str, Any], now: datetime) -> List[Dict[str, Any]]:
    """The flow rules, from the move log and the tables; a file that is missing gives no facts."""
    state = config["state_dir"]
    tables = [statemachine.as_json(table) for table in statesctl.tables()]

    def kept(*parts: str) -> Dict[str, Any]:
        return files.read_json(os.path.join(state, *parts))
    found = selfcheck.moves(log_lines(os.path.join(state, statemachine.LOG)))
    sides = (selfcheck.pr_sides(kept("dashboard-cards.json"), kept("merged", "read.json"), kept("myprs", "states.json"), now)
             + selfcheck.ticket_sides(kept("tickets", "read.json"), kept("tickets", "states.json"), now))
    return selfcheck.late(found, tables, now) + selfcheck.missed(found, tables, now) + selfcheck.truth(sides, tables, now)


def answer(config: Optional[Dict[str, Any]], lines: List[Dict[str, Any]], now: datetime) -> Dict[str, Any]:
    """The verdict {"green", "problems", "at"} over the health `lines` and every rule. A rule that cannot read its
    facts is a problem of its own, never a silent green. No config (it does not parse): the lines alone."""
    problems = selfcheck.checks(lines)
    if config:
        try:
            problems += app_problems(config, now) + flow_problems(config, now)
        except Exception as failure:                   # the answer must never fail: it says it could not look
            problems.append(selfcheck.problem("selfcheck", "the self-check could not look", None, one_line(failure)))
    return selfcheck.verdict(problems, now.strftime(clock.STAMP))


def main(words: List[str]) -> int:
    """Runs the health check fresh (what it finds goes to errors.log) and prints the verdict: 0 green, 1 not."""
    try:
        config: Optional[Dict[str, Any]] = prwatch.load()
    except Exception:                                  # does not parse, or not an object
        config, lines = None, [setup.config_line()]
    else:
        lines = setup.health(config, fresh=True)
        setup.health_report(lines, config["state_dir"])
    found = answer(config, lines, prwatch.clock())
    print(json.dumps(found) if "--json" in words else selfcheck.text(found))
    return 0 if found["green"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
