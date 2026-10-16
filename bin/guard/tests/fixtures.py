"""What the guard's tests share (test_rules.py, test_jirarules.py): the session's worktree, a temporary git folder
on its own branch, HOME and the temp folder made-up ones beside it, and check() asked as the hook asks it."""
import os
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import api  # noqa: E402

OWN = "feature/ABC-12-retry"
MERGES = "PR Watch's guard: this session never merges a PR. Leave the merge to your user."
LEASE = "PR Watch's guard: overwrite a branch only with --force-with-lease: drop --force, -f and the + before a branch."
BRANCHES = "PR Watch's guard: this session changes a branch only with its own git push."
JIRA = "PR Watch's guard: this session never writes to Jira. PR Watch moves the ticket itself when the build starts."

class Fixture:

    def setUp(self):
        self.tmp = os.path.realpath(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.work, self.ticket = os.path.join(self.tmp, "wt"), os.path.join(self.tmp, "tickets", "ABC-12")
        self.home, self.temp = os.path.join(self.tmp, "home"), os.path.join(self.tmp, "temp")
        for folder in (self.work, self.ticket, self.home, self.temp):
            os.makedirs(folder)
        subprocess.run(["git", "init", "--quiet", self.work], check=True)
        subprocess.run(["git", "-C", self.work, "checkout", "--quiet", "-b", OWN], check=True)
        self.limits = dict(api.limits([self.work, self.ticket], branches=[OWN], jira_site="acme.atlassian.net"),
                           folders=[self.work, self.ticket, self.temp])   # the temp folder: the made-up one
        self.env = {"HOME": self.home, "TMPDIR": self.temp + "/"}

    def bash(self, command, cwd=None):
        return api.check({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": cwd or self.work},
                         self.limits, self.env)

    def refused(self, commands, said=None):
        for command in commands:
            with self.subTest(command=command):
                why = self.bash(command)
                self.assertTrue(why.startswith("PR Watch's guard: "), f"not refused: {command}")
                if said:
                    self.assertEqual(why, said)

    def allowed(self, commands):
        for command in commands:
            with self.subTest(command=command):
                self.assertEqual(self.bash(command), "")

    def outside(self, where):
        return f"PR Watch's guard: this session writes only in {', '.join(self.limits['folders'])}, not in {where}."
