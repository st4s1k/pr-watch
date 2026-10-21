"""New ticket on the dashboard (bin/newticket/): its addresses, with what a chat's session does outside the feature
(bin/chatstart.py's ACTS: it ends the chat's session when a ticket is created)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import chatstart  # noqa: E402
import neededtell  # noqa: E402
import prwatch  # noqa: E402
from newticket import api as newticket  # noqa: E402

# GET /api/newticket/draft and /needed; POST create, update, needed/open and needed/dismiss; a ticket made for a ticket's
# session's ask is told to that session (neededtell.after)
ROUTES = newticket.routes(prwatch.HOST, chatstart.ACTS, after=neededtell.after)
