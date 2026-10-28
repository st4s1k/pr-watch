#!/usr/bin/python3
"""My tickets' read of Jira that a check claimed, in a process of its own (bin/tickets/read.py): the check goes on at
once, and this process may outlive the watcher's. Each Jira request has its timeout (core/jira.py); a read that dies
is taken over by a later check after bin/tickets/read.py's STALE. Then it checks the tickets of your reviewed PRs
(bin/selfticket.py), then sorts the subtasks of a story of yours nobody has worked on (bin/tickets/triage.py).

Why: the maintainer, 2026-10-13, on a new ticket that took minutes to show: "just make it a part of check job", then
"make sure requests are async, to avoid long executions of check".

    ticketread.py read <state_dir> <at>    reads Jira for the try claimed at <at>
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import selfticket  # noqa: E402
import ticketfacts  # noqa: E402
from reviews import api as reviews  # noqa: E402
from checksteps import api as checksteps  # noqa: E402
from tickets import api as tickets  # noqa: E402


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "read":
        sys.exit(__doc__)
    config = prwatch.load()
    checksteps.jira_done(args[1], args[2], tickets.read_claimed(prwatch.HOST, config, args[1], args[2]))   # the panel's row
    selfticket.check(prwatch.HOST, config)
    tickets.triage.sort(prwatch.HOST, config, args[1], ticketfacts.on, reviews.model_chosen(config, reviews.PLANNING)[0],
                        prwatch.HOST.held(config, reviews.PLANNING, prwatch.clock()))


if __name__ == "__main__":
    main()
