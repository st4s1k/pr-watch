"""The devsession plugin: your Claude sessions and PR Watch's own session on a ticket or a PR: the session list, a
branch another worktree holds, the wait for a claim, the hold over your own work, the line a session keeps and its
Stop hook (README.md beside it). It hooks nothing: the top reaches its modules by name below."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

# ---------- the modules moved in whole (core/moved.py): `from devsession.api import branchholder` ----------
from core import moved  # noqa: E402
MODULES = ("branchholder", "claimwait", "devsession", "fixhold", "nowhook", "nowlines", "sessiondoing", "sessionnow", "stale", "tellwords", "ticketnames", "tiekey")
__getattr__ = moved.reach(__name__, MODULES)
