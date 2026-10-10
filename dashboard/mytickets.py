"""My tickets on the dashboard (bin/tickets/: the read of Jira, the tab's words, Start and Build it): its addresses,
with who is on each ticket from PR Watch's side (bin/ticketfacts.py) and what a start does outside the plugin
(bin/ticketstart.py's ACTS: the session's launch, Build it and your answer through the messenger, its end, Stop, and
Start in my session's own session, bin/ticketmine.py)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
import ticketfacts  # noqa: E402
import ticketstart  # noqa: E402
from tickets import api as tickets  # noqa: E402

# GET /api/tickets; POST read, start, build, the card's answer and stop, and a row's Start in my session
ROUTES = tickets.routes(prwatch.HOST, ticketfacts.on, ticketstart.ACTS)
LOCAL = tickets.LOCAL                                  # your instructions, your session: on the Mac only (LOCAL_ONLY)
