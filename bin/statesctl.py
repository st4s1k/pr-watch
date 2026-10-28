"""pr-watch-ctl.sh's states: every state table of PR Watch, its time limits and the next steps it expects, and the
path of the move log (state-machine.log), for a script that reads the log (the dev side's flow watch). Each table is
core/statemachine.py's as_json(); tables() is this module's Top, the tables of the parts that keep a state.
    statesctl.py [--json]"""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import statemachine  # noqa: E402
from rebase import api as rebase  # noqa: E402
from reviews import api as reviews  # noqa: E402
from settle import api as settle  # noqa: E402
from tickets import api as tickets  # noqa: E402
import prwatch  # noqa: E402


def tables() -> tuple:
    """Every table that keeps a state, in the order states --json prints them."""
    return (*tickets.TABLES, rebase.STACK_STATES, reviews.REVIEW_STATES, reviews.PASS_STATES, settle.FINDING_STATES)


def line(table: statemachine.Table) -> str:
    """One table in one line: its states, its limits and what it expects."""
    found = [f"{table.name}: {len(statemachine.states(table))} states"]
    if table.limits:
        found.append("limits: " + ", ".join(f"{state} {minutes} min" for state, minutes in table.limits.items()))
    if table.expects:
        found.append("expects: " + ", ".join(
            f"{state} → " + ", ".join(f"{name} {to} {minutes} min" for name, to, minutes in steps)
            for state, steps in table.expects.items()))
    return " · ".join(found)


def main(words: list) -> int:
    path = os.path.join(prwatch.load()["state_dir"], statemachine.LOG)
    if "--json" in words:
        print(json.dumps({"log": path, "tables": [statemachine.as_json(table) for table in tables()]}))
    else:
        print("\n".join(line(table) for table in tables()))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
