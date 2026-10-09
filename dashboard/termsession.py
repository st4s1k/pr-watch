"""Which tmux session Open terminal attaches (dashboard/server.py's POST /api/terminal/open): a PR's review session,
its window while it runs, else its latest session reopened with its memory (background.reopen()); with "dev", the
session Auto-fix started for the PR's ticket (bin/devstart.py), never reopened: it is yours, as one you open."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
import background  # noqa: E402
import devstart  # noqa: E402
from reviews import api as reviews  # noqa: E402

DEV_GONE = "the session Auto-fix started has ended, and it is never reopened"


def pick(config, repo_name, number, dev=False):
    """(its session {"name", "attach"}, True when reopened, the record its note and log come from: {"head",
    "startedAt", "session"}). Raises background.Nothing with why when there is nothing to open; a reopen that fails
    otherwise raises as it comes."""
    if dev:
        found = devstart.window(config, repo_name, number)
        if not found:
            raise background.Nothing(DEV_GONE)
        return found, False, found
    session = background.listing(config).get("sessions", {}).get(f"{repo_name}#{number}")
    reopened = not session or not background.alive(session["name"])
    if reopened:
        name = background.reopen(config, repo_name, number)
        session = {"name": name, "attach": background.attach_command(name)}
    return session, reopened, reviews.latest(config, repo_name, number) or {}
