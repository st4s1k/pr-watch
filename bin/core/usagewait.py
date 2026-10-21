"""The words of a pass a Usage tab limit holds (core/host.py, the pass.start point): "Waits: week budget · Tue 23:30".
`held` is the point's answer, {"limit", "until" (a stamp)}."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

BUILDING = "building"                                  # reviews/models.py's BUILDING, which the tickets part may not import
AUTOFIX = "autofix"                                    # the kind of Auto-fix's fix sessions; a ticket's and the answers are
                                                       # reviews/models.py's PLANNING, BUILDING and ANSWERS


def says(held, now=None):
    """"Waits: week budget · Tue 23:30": which limit holds, and when the pass goes on."""
    return f"Waits: {held['limit']} · {clock.when(held['until'], now)}"
