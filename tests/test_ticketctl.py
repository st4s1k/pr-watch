"""pr-watch-ctl.sh step and ask (bin/ticketctl.py): PR Watch's own session on a ticket says the step it starts and asks
you one question, kept in the ticket's folder for its row and card (bin/tickets/work.py). And the skill that session
follows, skills/pr-implement: shipped neutral, it names each command it reports with, as the ctl takes them. A sandbox
HOME; nothing reaches launchctl, gh or Jira."""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
HOME = tempfile.mkdtemp(prefix="pr-watch-ticketctl-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
import skillfiles  # noqa: E402
import ticketctl  # noqa: E402
from tickets import api as tickets  # noqa: E402

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
SKILL = os.path.join(REPO, "skills", "pr-implement", "SKILL.md")
T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)


class Commands(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "repos": [{"repo": "acme/api"}]}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])

    def ctl(self, *words):
        return subprocess.run([CTL, *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false",
                                       PR_WATCH_NOW="2026-10-09T14:41:00Z"))

    def test_step_and_ask_through_pr_watch_ctl_keep_what_the_session_said(self):
        done = self.ctl("step", "ABC-7", "plan")
        self.assertEqual((done.returncode, done.stdout), (0, "ABC-7: step plan\n"), done.stderr)
        done = self.ctl("ask", "ABC-7", "Which repo: api or web?")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("wait for the answer", done.stdout)
        kept = tickets.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("plan", "Which repo: api or web?", "2026-10-09T14:41:00Z"))

    def test_a_wrong_word_exits_2_with_why_and_keeps_nothing(self):
        for words, why in ((("step", "abc-7", "plan"), "no Jira key"), (("step", "ABC-7", "review"), "no step"),
                           (("ask", "ABC-7", ""), "one line"), (("step", "ABC-7"), "usage"),
                           (("ask", "ABC-7", "a", "b"), "usage")):
            code, said = ticketctl.run(self.state, list(words), T0)
            self.assertEqual(code, 2, words)
            self.assertIn("pr-watch-ctl.sh step" if why == "usage" else why, said, words)
        self.assertFalse(os.path.exists(os.path.join(self.state, "tickets")), "nothing kept")

    def test_its_usage_names_both(self):
        done = self.ctl("nothing-such")
        self.assertEqual(done.returncode, 2)
        self.assertIn("step <KEY> read|plan|planned|build|test|pr | ask <KEY>", done.stdout)


class Skill(unittest.TestCase):

    def setUp(self):
        with open(SKILL) as source:
            self.text = source.read()

    def test_it_ships_with_its_frontmatter_and_its_line_in_the_setup(self):
        self.assertTrue(self.text.startswith("---\nname: pr-implement\n"), "its frontmatter on line 1, as its folder")
        self.assertIn("pr-implement", skillfiles.names(REPO))
        self.assertIn("pr-implement", skillfiles.WHY)

    def test_it_names_each_step_and_the_ask_as_the_ctl_takes_them(self):
        for step in tickets.STEPS:
            self.assertIn(f"$CTL step $KEY {step}`", self.text, step)
        self.assertIn('$CTL ask $KEY "<one question>"', self.text)
        for part in ('"$PRW/bin/refs.py" sync', '"$PRW/bin/prwatch.py" repos', "$WORK/plan.md", "$WORK/notes.md",
                     "gh pr create --draft", "git push -u origin HEAD:<your branch>", "the jira-ticket skill",
                     "the writing-std skill", "the pr-fix skill", "$CTL report", "jira-fetch.sh", "jira-render.py"):
            self.assertIn(part, self.text)
        self.assertNotIn("jira-sync", self.text, "its sync writes a WORK.md in your own ticket folders")

    def test_it_never_merges_or_writes_to_jira(self):
        self.assertNotIn("gh pr merge", self.text)
        self.assertNotIn("jira-transition", self.text, "PR Watch makes the one move, never the session")
        self.assertIn("Never write to Jira", self.text)

    def test_neutral(self):
        for personal in ("/Users/", "~/Workspace", "tickets_dir"):
            self.assertNotIn(personal, self.text, "paths come from the config and the first prompt")


if __name__ == "__main__":
    unittest.main()
