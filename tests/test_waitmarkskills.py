"""The pr-implement and pr-fix skills tell their session to set the wait mark when it asks someone outside GitHub
and to clear it when the answer is in (bin/waitmark.py), so the ready check sees it. Reads the skills' files.
Milliseconds."""
import os
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class WaitMarkInSkills(unittest.TestCase):

    def test_each_skill_names_wait_and_unwait_at_the_ask(self):
        for skill in ("pr-implement", "pr-fix"):
            with open(os.path.join(REPO, "skills", skill, "SKILL.md"), encoding="utf-8") as source:
                text = " ".join(source.read().split())
            with self.subTest(skill=skill):
                self.assertIn('$CTL wait <repo> <pr> "<who>" "<what>"', text)
                self.assertIn("$CTL unwait <repo> <pr>", text)
                self.assertIn("outside GitHub", text)

    def test_each_skill_names_now_for_a_turn_that_ends_with_work_going(self):
        for skill in ("pr-implement", "pr-fix"):
            with open(os.path.join(REPO, "skills", skill, "SKILL.md"), encoding="utf-8") as source:
                text = " ".join(source.read().split())
            with self.subTest(skill=skill):
                self.assertIn('$CTL now <KEY or repo pr> "<doing>"', text)
                self.assertIn("--waits", text)
                self.assertIn("$CTL now", text)
                self.assertIn("--clear", text)


if __name__ == "__main__":
    unittest.main()
