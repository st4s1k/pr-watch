"""The ticket state machine's door as the session's command meets it (bin/ticketctl.py, bin/tickets/door.py): a step
word from a wrong state is refused with exit 2 and one line, and the ticket keeps its step. A temporary state folder;
seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
import ticketctl  # noqa: E402
from tickets import api, work  # noqa: E402

T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)
KEY = "ABC-11"


class DoorCommand(unittest.TestCase):

    def test_a_step_word_from_a_wrong_state_is_refused_with_exit_2_and_its_line(self):
        state = tempfile.mkdtemp(prefix="pr-watch-doorctl-")
        self.addCleanup(shutil.rmtree, state, True)
        for number, name in enumerate(("read", "plan", "planned", "build")):
            api.step(state, KEY, name, T0 + timedelta(minutes=number))
        code, line = ticketctl.run(state, ["step", KEY, "plan"], T0)
        self.assertEqual((code, line), (2, "ABC-11 is in build: plan is not a step from there"))
        self.assertEqual(work.record(state, KEY)["step"], "build")


if __name__ == "__main__":
    unittest.main()
