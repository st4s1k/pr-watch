"""The skills of PR Watch's sessions that write a commit or a PR (pr-implement, pr-fix) say no Claude or AI line goes
in it, and that this wins over Claude Code's own default. Reads the skills' files. Milliseconds."""
import os
import re
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
RULE = re.compile(r"No Claude or AI line.*wins over Claude Code's own default", re.S)


def skill(name):
    with open(os.path.join(REPO, "skills", name, "SKILL.md"), encoding="utf-8") as source:
        return source.read()


class NoClaudeLine(unittest.TestCase):

    def test_each_skill_that_writes_a_commit_or_a_pr_holds_the_rule(self):
        for name in ("pr-implement", "pr-fix"):
            text = skill(name)
            self.assertRegex(text, RULE, name)
            self.assertIn("Generated with Claude Code", text, f"{name} names the line Claude Code adds")
            self.assertIn("Co-Authored-By", text, f"{name} names the trailer Claude Code adds")


if __name__ == "__main__":
    unittest.main()
