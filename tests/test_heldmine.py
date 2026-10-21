"""Open in my session on a review a Usage tab limit holds (bin/heldmine.py, POST /api/usage/mine): your own Claude session
opens in your folder of the repo, named after the PR, its first prompt the review's skill line; only a PR a limit holds;
no folder or no Claude Code says why. No sandbox: temporary folders, tmux swapped out; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import files  # noqa: E402
import devhands  # noqa: E402
import heldmine  # noqa: E402
import ticketmine  # noqa: E402
from reviews import records  # noqa: E402

NOW = datetime(2026, 10, 21, 9, 0, tzinfo=timezone.utc)
HELD = {"limit": "week budget", "until": "2026-10-21T20:00:00Z"}


class Open(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pr-watch-heldmine-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.folder = os.path.join(self.tmp, "api")
        os.makedirs(self.folder)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [],
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com", "folder": self.folder}]}
        self.launched = []
        patched = mock.patch.object(ticketmine, "launch", side_effect=lambda *args: self.launched.append(args) or
                                    {"session": "s1", "name": args[3], "tmux": args[2], "where": args[1]})
        patched.start()
        self.addCleanup(patched.stop)

    def hold(self, key="api#7"):
        files.write_json(records.home(self.config, "usageheld.json"), {key: HELD})

    def test_a_held_review_opens_in_your_folder_named_after_the_pr_with_its_skill_line(self):
        self.hold()
        status, answer = heldmine.open(self.config, {"key": "api#7"}, NOW)
        self.assertEqual((status, answer["ok"]), (200, True))
        [(config, where, window, name, prompt)] = self.launched
        self.assertEqual((where, window, name, prompt), (self.folder, "pr-watch+mine-api-7", "Review api #7",
                                                         "Use the pr-review skill on api PR 7"))

    def test_a_pr_no_limit_holds_is_refused_and_nothing_starts(self):
        self.hold("api#8")
        status, answer = heldmine.open(self.config, {"key": "api#7"}, NOW)
        self.assertEqual((status, answer["ok"], self.launched), (409, False, []))
        self.assertIn("no limit holds it", answer["message"])
        self.assertEqual(heldmine.open(self.config, {"key": "nonsense"}, NOW)[0], 400)

    def test_no_folder_or_no_claude_says_why(self):
        self.hold()
        shutil.rmtree(self.folder)
        status, answer = heldmine.open(self.config, {"key": "api#7"}, NOW)
        self.assertEqual((status, answer["ok"], self.launched), (409, False, []))
        self.assertIn("api", answer["message"])
        os.makedirs(self.folder)
        ticketmine.launch.side_effect = devhands.Refused("Claude Code or tmux is not installed")
        self.assertEqual(heldmine.open(self.config, {"key": "api#7"}, NOW)[1]["message"],
                         "Claude Code or tmux is not installed")


if __name__ == "__main__":
    unittest.main()
