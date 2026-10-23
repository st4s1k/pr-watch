"""The skills tell a session how to search a package cache with `prw libfile` (NuGet included), so a raw find is not
tried and refused. Reads the skills' files. Milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def skill(name):
    with open(os.path.join(REPO, "skills", name, "SKILL.md"), encoding="utf-8") as source:
        return source.read()


class LibfileSearch(unittest.TestCase):

    def test_each_skill_with_a_cache_row_names_nuget_and_the_search_forms(self):
        for name in ("pr-review", "pr-implement", "pr-fix"):
            text = skill(name)
            self.assertIn("~/.nuget/packages", text, name)
            self.assertIn("--find", text, name)
            self.assertIn("--grep", text, name)

    def test_pr_review_says_a_raw_find_is_refused(self):
        self.assertIn("raw `find` or `grep`", skill("pr-review"))
