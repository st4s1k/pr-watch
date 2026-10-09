"""The pulse's address on the dashboard (the host's routes point):
    POST /api/pulse/visit   {}: the dashboard opened or showed again on the Mac (visit.py); only on the Mac (the
                            dashboard's LOCAL_ONLY), never from the phone. Answers {"ok": true}."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from pulse import visit  # noqa: E402

VISIT = "/api/pulse/visit"
LOCAL = (VISIT,)                                       # your visits on this Mac: never the phone's


def visited(request, state_dir):
    visit.seen(state_dir, clock.clock())
    return 200, {"ok": True}


TABLE = {("POST", VISIT): visited}
