"""The pr-implement and pr-fix skills tell their session what to do with a teammate's comment that comes after the
PR merged, inside its ticket: ask first (`$CTL question`), change nothing; DECISIONS "A teammate's comment that comes
after your PR merged". The rule lives in pr-implement/references/rules.md; each skill must point at that file.
Reads the skills' files. Milliseconds."""
import os
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RULES = os.path.join(REPO, "skills", "pr-implement", "references", "rules.md")


class AfterMergeInSkills(unittest.TestCase):

    def test_each_skill_asks_first_and_names_both_ways(self):
        for skill in ("pr-implement", "pr-fix"):
            with open(os.path.join(REPO, "skills", skill, "SKILL.md"), encoding="utf-8") as source:
                skill_text = " ".join(source.read().split())
            with open(RULES, encoding="utf-8") as source:
                text = " ".join(source.read().split())
            with self.subTest(skill=skill):
                self.assertIn("pr-implement/references/rules.md" if skill == "pr-fix" else "references/rules.md", skill_text)
                self.assertIn("A teammate's comment after the PR merged", text)
                self.assertIn('`$CTL question <KEY>`', text)
                self.assertIn('"New PR on <KEY>" and "New ticket"', text)
                self.assertIn("<merged branch>-review", text)
                self.assertIn("ticket-needed", text)


if __name__ == "__main__":
    unittest.main()
