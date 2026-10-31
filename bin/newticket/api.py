"""The New ticket feature: a chat on My tickets drafts a Jira ticket from what you paste, and PR Watch's server creates or
edits it only when you press (README.md beside it: what it takes, what it gives, the files it owns). The chat is the
chat part (bin/chat/) with this feature's spec; the session drafts with `pr-watch-ctl.sh ticket-draft`.

SPEC joins bin/chatuses.py's list. routes(host, acts, after) gives the dashboard its addresses; `after(config, ask)` is told when a ticket answers a ticket's
session's ask (bin/neededtell.py). needed is the asks of a ticket's session (needed.py). created(state_dir) is the keys
of the tickets it made, for My tickets' flow (kept by bin/tickets/newkeys.py)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from newticket import addresses, clean, ctl, draft, needed, spec  # noqa: E402
from tickets.api import newkeys  # noqa: E402

SPEC = spec.SPEC
created = newkeys.of
run_ctl = ctl.main                                     # pr-watch-ctl.sh ticket-draft, on the host (bin/ticketdraftctl.py)
routes = addresses.table                               # routes(host, acts, after=None)
# a ticket's session says a ticket is needed or takes it back (bin/newticket/neededctl.py); the top tells it the key once made
ask, take_tell, told, untold, withdraw = needed.ask, needed.take_tell, needed.told, needed.untold, needed.withdraw
KEY, clean_notes = draft.KEY, clean.clean              # a ticket key's pattern; notes with a pasted secret cut: (text, what was cut)

# ---------- the module moved in whole (core/moved.py): `from newticket.api import neededctl` ----------
from core import moved  # noqa: E402
MODULES = ("neededctl",)
__getattr__ = moved.reach(__name__, MODULES)
