"""The line each PR Watch session keeps about itself: what it does now and, when it waits, for what and for whom
(`pr-watch-ctl.sh now`, bin/devsession/sessionnow.py). One file in the state folder, one entry per ticket or PR:

    {"API-12": {"doing", "waits", "on", "at", "session"}, "api#199": {...}}

`at` is when the session set it; `session` is its Claude Code session id, so the Stop hook (bin/devsession/nowhook.py) knows whose
line it is. Why: the maintainer, 2026-10-19: a session's own window said what it waited for, the page did not."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import files  # noqa: E402

FILE = "session-now.json"


def path(state_dir):
    return os.path.join(state_dir, FILE)


def read(state_dir):
    """{ticket key or "<repo>#<PR>": its line}; {} when none is set."""
    return {key: line for key, line in files.read_json(path(state_dir)).items() if isinstance(line, dict)}


def keep(state_dir, key, line):
    """`line` is the entry of `key`, the old one gone."""
    files.put_key(path(state_dir), key, line)


def drop(state_dir, key):
    """The entry of `key` goes; no entry is no fault."""
    files.drop_keys(path(state_dir), [key])
