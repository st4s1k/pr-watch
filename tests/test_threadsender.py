"""A review's answer to your session's reply goes to that session through the one door (bin/reviews/tell.py): once,
one line in actions.log, and not again after a send that got no answer in time (bin/threadsender.py). Temporary state
folder, a fake send."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import devcheckouts  # noqa: E402
from reviews import api as reviews  # noqa: E402
import threadsender  # noqa: E402
from thread import api as thread  # noqa: E402

ROW = {"pid": 1, "session": "id-api", "name": "API-12", "cwd": "/work/api", "busy": False, "tmux": "",
       "pr_watch": False, "headless": False, "messaging": True}
TEXT = "review: Fixed?"


class Give(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}
        os.makedirs(self.config["state_dir"])
        self.sent, self.answer = [], ("sent", "")
        folder = mock.patch.object(devcheckouts, "with_folder", lambda config, repo, number, row, text: text)
        folder.start()
        self.addCleanup(folder.stop)
        went = mock.patch.object(thread, "went")
        self.went = went.start()
        self.addCleanup(went.stop)

    def send(self, config, target, text):
        self.sent.append(text)
        return self.answer

    def give(self):
        answers = [{"kind": "answer", "for": "id-api", "who": "review", "text": "Fixed?"}]
        failed = threadsender.give(self.config, "api", 200, [(ROW, answers)], lambda answers, row: TEXT, None,
                                   send=self.send)
        return failed, answers

    def actions(self):
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            return source.read()

    def test_each_session_gets_its_answers_once_through_the_door(self):
        failed, answers = self.give()
        self.assertEqual(failed, [])
        self.assertEqual(self.sent, [f"{TEXT}\n\n{reviews.mark_of(TEXT)}"])
        self.assertEqual(self.actions().count("by messenger, sent"), 1)
        self.went.assert_called_once_with(self.config["state_dir"], "api", 200, answers)

    def test_an_answer_with_no_answer_in_time_is_not_given_again(self):
        self.answer = ("failed", "no answer in 30 s")
        with mock.patch.object(reviews.TellHands, "pause"):
            self.assertEqual(self.give()[0], [])
            self.assertEqual(self.give()[0], [])
        self.assertEqual(len(self.sent), 1)
