"""A reviewing card shows the review's steps and what it did, live, as the GitHub status does: the six steps, the rows
of "What the review did" and what the card reads of the pass's files are the reviews plugin's own (bin/reviews/tests/:
test_steps, test_actions, test_passcard, test_passloop). Here what the top adds: a private review's session may write
its own status file and is asked to (bin/selfreview.py), and a Stop or its time limit drops its steps
(bin/background.py end_pass()). The maintainer: "it's also weird that I don't see the review steps in the UI except
some colored pills". No sandbox: plain functions, a temporary folder."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
from core import commands  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}


class PrivatePass(unittest.TestCase):
    """Your own PRs: a private review has no lock and no status on GitHub, so its steps begin here at self-start."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-cardsteps-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}

    def test_its_session_may_write_its_own_status_file_and_is_asked_to(self):
        with mock.patch.dict(os.environ, {"HOME": "/Users/me x"}):
            rules = selftools.allowed_tools({"state_dir": "/s"}, "api", background.spelled, "/x/bin", 199)
            other = selftools.allowed_tools({"state_dir": "/s"}, "api", background.spelled, "/x/bin")
        self.assertIn("Edit(//s/background/pr-watch-api-199/status)", rules)
        self.assertEqual([rule for rule in other if "/background/" in rule], [], "a reopened or channel session: not")
        prompt = selfreview.prompt({"state_dir": "/s", "repos": []}, API, 199, "s1", "pr-watch-api-199", 30, 30, "/x/bin")
        self.assertIn('line 1 "<step> <what is happening>" ("2 reading the ticket", "3 reading the code"', prompt)
        self.assertIn("and nothing else anywhere but that status file", prompt)

    def test_a_stop_or_its_time_limit_drops_its_steps(self):
        status = reviews.status_path(self.config, "api", 199)
        reviews.begin_status(status, reviews.PRIVATE_SKIPS)
        none = subprocess.CompletedProcess([], 0, "", "")         # ps: no loop of that file runs
        with mock.patch.object(commands, "outside", return_value=none) as ps:
            self.assertEqual(background.end_pass(self.config, {"private": True, "name": "pr-watch-api-199",
                                                               "session": "s1", "repo": "api", "pr": 199},
                                                       "stopped"), "")
        self.assertEqual(ps.call_args_list[0][0][0], ["ps", "-axo", "pid=,command="], "its loop looked for and stopped")
        self.assertFalse(os.path.exists(status), "Stop or its time limit: no step left on its card")


if __name__ == "__main__":
    unittest.main()
