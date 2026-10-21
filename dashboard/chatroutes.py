"""The chat on the dashboard (bin/chat/: the thread, the session, the ctl): its addresses, with what a chat's session does
outside the feature (bin/chatstart.py's ACTS: its launch, what you type to it, its end)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import chatstart  # noqa: E402
import prwatch  # noqa: E402
from chat import api as chat  # noqa: E402

# GET /api/chat; POST open, send, stop, close and undo
ROUTES = chat.routes(prwatch.HOST, chatstart.ACTS)
