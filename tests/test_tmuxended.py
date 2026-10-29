"""One function says whether and how a session ended (core/tmux.ended()), on every tmux server PR Watch uses: each
caller asks it, and its words live only in core/tmux.py's constants. Seconds."""
import os
import re
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import fakes, tmux  # noqa: E402
from reviews import tell  # noqa: E402
import reviewstop  # noqa: E402

WINDOWS = {"up-new": {}, "up-old": {"server": tmux.OLD_SERVER}, "dead-old": {"server": tmux.OLD_SERVER, "dead": "exited with status 3"},
           "dead-new": {"dead": "was stopped by signal kill"}}
WORDS = ("its window is gone", "exited with status ", "was stopped by signal ")


class Ended(unittest.TestCase):
    def setUp(self):
        patch = mock.patch.object(tmux, "run", fakes.Tmux(WINDOWS))
        patch.start()
        self.addCleanup(patch.stop)

    def test_it_reads_the_same_on_both_servers(self):
        self.assertEqual([tmux.ended(name) for name in ("up-new", "up-old")], ["", ""])
        self.assertEqual(tmux.ended("dead-old"), "exited with status 3")
        self.assertEqual(tmux.ended("dead-new"), "was stopped by signal kill")
        self.assertEqual(tmux.ended("nowhere"), tmux.GONE)

    def test_every_caller_reads_a_session_on_the_old_server_as_running(self):
        self.assertEqual(reviewstop.how_ended("up-old"), "")
        self.assertEqual(tell.Hands().window_gone("up-old"), "")

    def test_every_caller_reads_a_closed_window_as_gone(self):
        self.assertEqual(reviewstop.how_ended("nowhere"), "its window is gone")
        self.assertEqual(tell.Hands().window_gone("nowhere"), "its window is gone")

    def test_a_session_ended_on_the_old_server_reads_ended_from_every_caller(self):
        self.assertEqual(reviewstop.how_ended("dead-old"), "exited with status 3")
        self.assertEqual(tell.Hands().window_gone("dead-old"), "exited with status 3")


class Words(unittest.TestCase):
    def test_the_words_live_only_in_the_constants(self):
        found = []
        for folder, dirs, files in os.walk(os.path.join(REPO, "bin")):
            dirs[:] = [d for d in dirs if d not in ("tests", "__pycache__")]
            for name in files:
                path = os.path.join(folder, name)
                if not name.endswith(".py") or name == "fakes.py" or path.endswith(os.path.join("core", "tmux.py")):
                    continue
                with open(path, encoding="utf-8") as handle:
                    found += [f"{os.path.relpath(path, REPO)}:{n}" for n, line in enumerate(handle, 1)
                              if any(word in line for word in WORDS)]
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
