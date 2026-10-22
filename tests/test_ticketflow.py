"""What My tickets' flow asks outside its plugin (bin/tickets/ticketflow.py): the working hours now. No sandbox: the clock
given."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402
from tickets import ticketflow  # noqa: E402

CONFIG = {"state_dir": "/nowhere", "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}


class Working(unittest.TestCase):

    def test_the_working_hours_now(self):
        for active in (True, False):
            with mock.patch.object(ticketflow.settings, "working_hours", return_value={"active": active}) as hours:
                self.assertIs(ticketflow.FACTS.working(CONFIG), active)
            self.assertIs(hours.call_args.args[0], CONFIG)


if __name__ == "__main__":
    unittest.main()
