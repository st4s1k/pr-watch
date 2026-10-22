"""The failingchecks feature: what a failing-check pass found on each PR, kept in the state folder, and how it reads on
GitHub (README.md beside it: what it takes, what it gives, the file it owns). It hooks nothing: the watcher's check,
the pass's commands, end-pass's triage note and the My PRs card (bin/checkpass.py, dashboard/mine.py) call these."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from failingchecks import findings, record, words  # noqa: E402

FILE_NAME, LOOK = findings.FILE_NAME, record.LOOK
read, of, change, forget = record.read, record.of, record.change, record.forget   # the record
due, marked, anew, latest = record.due, record.marked, record.anew, record.latest   # which failures a pass is due for
required = record.required                             # only the checks GitHub requires get a pass
shown, block = record.shown, record.block              # what the section says now
into, has_section, comment, is_comment = words.into, words.has_section, words.comment, words.is_comment   # on GitHub
read_findings, parse_findings, dodges = findings.read, findings.parse, findings.dodges   # the pass's file

# ---------- the modules moved in whole (core/moved.py): `from failingchecks.api import checkread` ----------
from core import moved  # noqa: E402
MODULES = ("checkread", "scanreport")
__getattr__ = moved.reach(__name__, MODULES)
