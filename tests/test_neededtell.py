"""The ticket created for a ticket's session's ask is told to that session, in one line naming the key (bin/neededtell.py):
the asking session first (a ticket's, then a fix session's), else the story's running session; with none running nothing is
sent, and the next check tells it once, when a session runs. Fake sends: nothing reaches a session. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from newticket import needed  # noqa: E402
from tickets import starts  # noqa: E402
import devstart  # noqa: E402
import neededtell  # noqa: E402
from reviews import api as reviews  # noqa: E402

STORY = "SHOP-4953"
WHAT = "Refund in the payments service"


class Told(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="needed-tell-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state}
        self.sent = []
        patch = mock.patch.object(reviews, "tell", lambda config, record, text, **more: (self.sent.append((record["session"], text)), ("sent", ""))[1])
        patch.start()
        self.addCleanup(patch.stop)

    def created(self, session="s-ticket"):
        found, _ = needed.ask(self.state, "SHOP-4954", STORY, WHAT, "Another repo", session, "", "2026-10-21T10:00:00Z")
        needed.chatting(self.state, found["id"], "c1", "open")
        return needed.created(self.state, "c1", "SHOP-5001")

    def running(self, session, story=STORY):
        files.write_json(starts.path(self.state), {story: {"state": "started", "session": session, "name": story, "where": "/w", "tmux": "t"}})

    def test_the_asking_ticket_session_is_told_one_line_naming_the_key(self):
        self.running("s-ticket")
        files.write_json(starts.path(self.state), {STORY: {"state": "started", "session": "s-other", "name": "n", "where": "/w", "tmux": "t"},
                                                   "SHOP-7": {"state": "started", "session": "s-ticket", "name": "n7", "where": "/w7", "tmux": "t7"}})
        found = self.created()
        neededtell.due(self.config, found)
        [(session, line)] = self.sent
        self.assertEqual(session, "s-ticket")
        for words in ("SHOP-5001 is created", f'"{WHAT}"', f"a subtask of {STORY}", "assigned to your user", "Waiting on"):
            self.assertIn(words, line)
        self.assertNotIn("\n", line)
        self.assertEqual(needed.untold(self.state), [])

    def test_a_fix_session_that_asked_is_told(self):
        files.write_json(devstart.path(self.config), {"SHOP-4954 in api": {"state": "started", "session": "s-fix", "name": "SHOP-4954 · Fixing #9",
                                                                           "where": "/w", "tmux": "t", "ticket": "SHOP-4954"}})
        neededtell.due(self.config, self.created(session="s-fix"))
        self.assertEqual([one[0] for one in self.sent], ["s-fix"])

    def test_when_it_has_ended_the_storys_running_session_is_told(self):
        self.running("s-story")
        neededtell.due(self.config, self.created(session="s-gone"))
        self.assertEqual([one[0] for one in self.sent], ["s-story"])

    def test_with_no_session_nothing_is_sent_and_the_next_check_tells_it_once(self):
        found = self.created()
        neededtell.due(self.config, found)
        self.assertEqual(self.sent, [])
        self.assertEqual(len(needed.untold(self.state)), 1)
        self.running("s-late")
        neededtell.due(self.config)
        neededtell.due(self.config)
        self.assertEqual([one[0] for one in self.sent], ["s-late"], "told once")
        self.assertEqual(needed.untold(self.state), [])

    def test_a_check_during_a_send_does_not_tell_it_twice(self):
        self.running("s-ticket")
        found = self.created()
        again = []

        def slow(config, record, text, **more):
            neededtell.due(self.config)                 # the check comes while the first send runs
            again.extend(self.sent)
            self.sent.append((record["session"], text))
            return "sent", ""
        with mock.patch.object(reviews, "tell", slow):
            neededtell.due(self.config, found)
        self.assertEqual((again, len(self.sent)), ([], 1))

    def test_a_send_that_failed_is_tried_again_at_the_next_check(self):
        self.running("s-ticket")
        found = self.created()
        with mock.patch.object(reviews, "tell", lambda *a, **k: ("failed", "no")):
            neededtell.due(self.config, found)
        self.assertEqual(len(needed.untold(self.state)), 1)
        neededtell.due(self.config)
        self.assertEqual(needed.untold(self.state), [])


if __name__ == "__main__":
    unittest.main()
