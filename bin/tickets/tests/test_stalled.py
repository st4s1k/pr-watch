"""A subtask left at its plan with no session (stalled.py): its row says what it waits for while a subtask it needs is
not merged or closed, and nothing once there is none (the row has Start). Pure words, a temporary state folder;
seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import own, read, starts, states, work  # noqa: E402

NOW = datetime(2026, 10, 29, 12, 41, tzinfo=timezone.utc)
STARTED = {"key": "ABC-11", "repo": "api", "why": "from the parent's PRs", "state": "started"}


class Lines(unittest.TestCase):

    def test_a_subtask_left_at_plan_says_what_it_waits_for(self):
        """Bug (2026-10-29): API-5158's session ended at its plan; its row said "No session on it." after API-5159 closed."""
        state = tempfile.mkdtemp(prefix="pr-watch-stalled-")
        self.addCleanup(shutil.rmtree, state, True)
        story = {"key": "ABC-1", "status": "In Progress", "category": "indeterminate", "parent": None, "subtask": False}
        sub = dict(story, key="ABC-12", parent={"key": "ABC-1"}, subtask=True, dependsOn=["ABC-11"])
        first = dict(sub, key="ABC-11", dependsOn=[])
        files.write_json(read.path(state), {"rows": [story, first, sub]})
        files.write_json(starts.path(state), {"ABC-1": STARTED})
        work.step(state, "ABC-11", "build", NOW)
        states.seen(state, states.STEP, "ABC-12", "plan", states.BY_SESSION)
        self.assertEqual(own.lines(state, {})["ABC-12"]["text"], "it waits for ABC-11.")
        files.write_json(read.path(state), {"rows": [story, dict(first, status="Closed", category="done"), sub]})
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, state="ended")})
        self.assertNotIn("ABC-12", own.lines(state, {}), "nothing to wait for: its row has Start")


if __name__ == "__main__":
    unittest.main()
