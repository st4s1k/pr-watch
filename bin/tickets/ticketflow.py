"""What My tickets' flow asks outside the tickets plugin (bin/tickets/flow.py: Facts): whether the working hours hold
now (its steps are automatic work). bin/ticketstart.py gives it to the watcher's turn after each check."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import clock  # noqa: E402
from settings import api as settings  # noqa: E402


class Facts:
    """bin/tickets/flow.py's Facts, read from the state folder."""

    def working(self, config):
        return settings.working_hours(config, clock.clock().astimezone())["active"]


FACTS = Facts()
