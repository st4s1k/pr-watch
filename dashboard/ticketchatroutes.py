"""The Ticket chat on the dashboard (bin/ticketchat/): its address, GET /api/ticketchat, the closed rows' lines of the
ticket groups on My PRs."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
from ticketchat import api as ticketchat  # noqa: E402

ROUTES = ticketchat.routes(prwatch.HOST)
