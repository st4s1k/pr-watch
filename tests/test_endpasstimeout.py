"""The pr-review skill tells the pass to run end-pass with a long Bash timeout: on a big PR it runs past the 120 s
default, goes to the background and the session reports an error (error records f417547e9bc9, 0ddef955149a).
Reads the skill's file. Milliseconds."""
import os
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class EndPassTimeout(unittest.TestCase):

    def test_the_skill_gives_end_pass_a_600000_ms_bash_timeout(self):
        with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md"), encoding="utf-8") as source:
            text = " ".join(source.read().split())
        self.assertIn("Give the `end-pass` Bash call a timeout of 600000 ms", text)


if __name__ == "__main__":
    unittest.main()
