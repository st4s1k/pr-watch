"""The logs plugin: each log of the state folder holds today; once a day it moves to archive/<name>-<day>.log.gz, kept
keep_logs_days (README.md beside it: what it takes, what it gives, the files it owns). register(host) plugs it in."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from logs import rotate  # noqa: E402

ARCHIVE = rotate.ARCHIVE
KEEP_DAYS = 7                                          # days an archive stays when the setting is not there
due = rotate.due                                       # (state_dir, today (a date), keep_days): the day's move
read_past = rotate.read_past                           # (state_dir, name, days, today) -> the archived days' lines alone
read_days = rotate.read_days                           # (state_dir, name, days, today) -> a log's lines, oldest first


def register(host):
    """The day's move at the start of the first check of the day (check.start). keep_logs_days is one of
    config.json's own keys."""
    host.on("check.start", lambda config, state_dir, at: due(state_dir, host.clock().astimezone().date(),
                                                       config.get("keep_logs_days", KEEP_DAYS)))
