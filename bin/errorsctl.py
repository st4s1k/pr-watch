"""pr-watch-ctl.sh's errors, errors-ack and report: their command line. The commands are the errors feature's
(bin/errors/ctl.py), run on the app's host; this module is also their Top, what they need of the rest of PR Watch:
the config, a repo by its name and a Claude Code session's name. A private review's report goes on to its ticket's
session (bin/reporttell.py, on the host's report.filed point).
    errorsctl.py list [--all] [--json] | ack <id>... | --all
    errorsctl.py report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from errors import api as errors  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import reporttell  # noqa: E402


def load():
    return prwatch.load()


def find_repo(config, key):
    return prwatch.find_repo(config, key)


def named(session_id):
    return health.named(session_id)


if __name__ == "__main__":
    reporttell.register(prwatch.HOST)                  # a private review's report: to its ticket's session
    errors.run_ctl(prwatch.HOST, sys.modules[__name__], sys.argv[1:])
