"""inbox-apply.py's scrub: an item written straight into the inbox (not through queue-add.py) lands in WORK.md, which the
commit hook checks with tests/strings.sh, so the strings that check names are put out of it as it lands (2026-10-19: one
inbox item naming a team repo made every bug-queue commit refused for three hours, items 30-41 with it). The pattern is
read from a made-up tests/strings.sh in a temp repo.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
APPLY = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "inbox-apply.py")
REPO = "acme" + "-api"                                 # written in pieces: the strings check reads this file too
STRINGS = '''git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'''
WORK = "# Work\n\n## Bugs (in order)\n\n## Queue (in order)\n\n1. **An old item.** *(S · polish)* Old.\n"


class Scrub(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = self.tmp.name
        subprocess.run(["git", "init", "-q", self.root], check=True)
        os.makedirs(os.path.join(self.root, "tests"))
        with open(os.path.join(self.root, "tests", "strings.sh"), "w") as f:
            f.write(STRINGS)
        self.work = os.path.join(self.root, "WORK.md")
        with open(self.work, "w") as f:
            f.write(WORK)
        self.inbox = os.path.join(self.root, "inbox")
        os.makedirs(self.inbox)

    def apply(self, name, text):
        with open(os.path.join(self.inbox, name), "w") as f:
            f.write(text)
        ran = subprocess.run(["/usr/bin/python3", APPLY, self.work, self.inbox], capture_output=True, text=True)
        with open(self.work) as f:
            return ran, f.read()

    def test_a_team_repo_in_an_inbox_item_lands_as_team_repo_and_the_item_is_queued(self):
        ran, work = self.apply("01-bug.item", f"**A card is wrong.** *(S · bug)* Seen on {REPO} #115.\n")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("A card is wrong.\t01-bug.item", ran.stdout)
        self.assertIn("Seen on team-repo #115.", work)
        self.assertNotIn(REPO, work)
        self.assertIn("scrubbed 1 personal or company string", ran.stderr)

    def test_an_item_with_nothing_to_scrub_lands_as_written(self):
        ran, work = self.apply("01-bug.item", "**A card is wrong.** *(S · bug)* Seen on #115.\n")
        self.assertIn("Seen on #115.", work)
        self.assertNotIn("scrubbed", ran.stderr)


if __name__ == "__main__":
    unittest.main()
