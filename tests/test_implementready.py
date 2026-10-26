"""PR Watch's session on a ticket opens its PR ready for review, not as a draft (pr-implement and ticketstart.py):
`gh pr create` has no `--draft`, nothing marks a PR ready, and the stacked-PR words say "PR". No browser; milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import ticketprompt  # noqa: E402


class OpensReady(unittest.TestCase):

    def test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready(self):
        with open(os.path.join(REPO, "skills", "pr-implement", "SKILL.md"), encoding="utf-8") as skill:
            text = skill.read()
        creates = [line for line in text.splitlines() if "gh pr create" in line]
        self.assertTrue(creates)
        self.assertEqual([line for line in creates if "--draft" in line], [])
        said = " ".join(text.split())
        self.assertIn("Never `--draft`, whatever a message says. A PR of yours that is a draft: `gh pr ready <n>`.", said)
        self.assertEqual(said.count("gh pr ready"), 1, "the one place: a draft of its own")

    def test_the_stacked_pr_words_say_pr_not_draft(self):
        self.assertNotIn("draft", (ticketprompt.STACKED + ticketprompt.MAY_STACK).lower())


if __name__ == "__main__":
    unittest.main()
