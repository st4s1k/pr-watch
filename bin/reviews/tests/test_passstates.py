"""The review passes as tables of the ticket state machine (bin/reviews/passstates.py): a review of one head runs,
ends or is stopped, a second pass on an ended head (for what came since) runs again; a short pass is queued, waits,
runs, ends or is stopped. Their lines in state-machine.log come from the pass's end (passend.py). Plain functions, a
temporary folder. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files, statemachine  # noqa: E402
from reviews import api, passend, passloop, passstates, records  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

HEAD = "9c5502d1e2f3a4"


class Lines(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-passstates-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}
        os.makedirs(os.path.dirname(passloop.status_path(self.config, "api", 7)))
        self.top = mock.Mock()
        self.top.clock.return_value = datetime(2026, 10, 21, 11, 37)

    def log(self):
        with open(os.path.join(self.folder, statemachine.LOG)) as source:
            return [line.split(" ", 1)[1] for line in source.read().splitlines()]

    def record(self, **more):
        return dict({"repo": "api", "pr": 7, "name": records.session_name("api", 7), "session": "s1",
                     "startedAt": "2026-10-21T11:31:00Z", "head": HEAD}, **more)

    def test_a_second_pass_on_an_ended_head_runs_again(self):
        files.write_json(os.path.join(self.folder, "background", "sessions.json"), {"k": self.record()})
        api.review_moved(self.folder, "api", 7, HEAD, "running", "session")
        with mock.patch.object(passend.startsoon, "freed"), mock.patch.object(passend.jobwait, "ended"):
            passend.ended(self.top, self.config, "s1")
        api.review_moved(self.folder, "api", 7, HEAD, "running", "session")
        self.assertEqual(self.log(), [
            "review api#7@9c5502d: none → running by session v1",
            "review api#7@9c5502d: running → ended by session v2",
            "review api#7@9c5502d: ended → running by session v3"])

    def test_a_text_pass_begun_says_so_in_the_line(self):
        files.write_json(os.path.join(self.folder, "background", "sessions.json"),
                         {"k": self.record(textOnly=True)})
        open(os.path.join(self.folder, "background", "sessions.json.lock"), "w").close()
        self.top.start_path.return_value = os.path.join(self.folder, "none.json")
        self.top.save_sessions = mock.Mock()
        passend.begun(self.top, self.config, "s1")
        self.assertEqual(self.log(), ["review api#7@9c5502d: none → running by app v1 · text only"])

    def test_a_pass_stopped_logs_stopped_and_a_head_of_none_logs_nothing(self):
        api.review_moved(self.folder, "api", 7, HEAD, "running", "session")
        with mock.patch.object(passloop, "stop"):
            passend.end_pass(self.top, self.config, self.record(private=True), "stopped")
        api.review_moved(self.folder, "api", 7, None, "running", "session")
        self.assertEqual(self.log()[1:], ["review api#7@9c5502d: running → stopped by app v2"])

    def test_a_short_pass_stopped_or_ended_logs_its_own_table(self):
        stub = mock.Mock(NOUN="stub pass", GONE="gone")
        shortpasses.register_kind("stubpass", "stubQueued", "stub", lambda: stub)
        self.addCleanup(shortpasses.TABLE.pop, "stubpass", None)
        passstates.short(self.folder, "api", 7, "stubpass", "queued", "app")
        passstates.short(self.folder, "api", 7, "stubpass", "running", "app")
        with mock.patch.object(passloop, "stop"):
            passend.end_pass(self.top, self.config, self.record(stubpass={"head": "a"}), "stopped")
        passstates.short(self.folder, "api", 8, "stubpass", "dropped", "app")        # never in line: nothing
        self.assertEqual(self.log()[2:], ["pass api#7:stubpass: running → stopped by app v3"])


if __name__ == "__main__":
    unittest.main()
