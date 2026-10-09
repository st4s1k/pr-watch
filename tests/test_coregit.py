"""git as PR Watch's code runs it (bin/core/git.py): a login given to one command wins over the clone's at hand
(core.git.AUTH) instead of failing on the repeated name. No git started: subprocess.run is a stand-in. Seconds."""
import os
import subprocess
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import git  # noqa: E402


class Run(unittest.TestCase):

    def test_a_login_given_to_one_command_wins_over_the_clone_s(self):
        done = subprocess.CompletedProcess([], 0, "out\n", "")
        with mock.patch.dict(git.AUTH, {"GH_HOST": "clone.example", "GIT_TERMINAL_PROMPT": "0"}), \
                mock.patch.object(git.subprocess, "run", return_value=done) as ran:
            self.assertEqual(git.run("/nowhere", "worktree", "prune", env={"GH_HOST": "pr.example"}), (0, "out", ""))
        env = ran.call_args.kwargs["env"]
        self.assertEqual((env["GH_HOST"], env["GIT_TERMINAL_PROMPT"]), ("pr.example", "0"),
                         "the command's own login, the rest of the clone's kept")


if __name__ == "__main__":
    unittest.main()
