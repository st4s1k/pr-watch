"""The rows of Settings' lists (bin/settings/rows.py): a problem names its own row, a rule by its number as Settings
shows it (the most specific on top), and the page checks each row by the same table. Plain functions: seconds. The
page's red rows: tests/test_components.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from settings import api  # noqa: E402


class Rows(unittest.TestCase):

    def test_a_problem_names_its_own_row_and_a_rule_its_number_as_settings_shows_it(self):
        groups, rules, problem = api.review_rules({"groups": {"web": ["mia", "lena"]}, "rules": [
            {"repo": "api", "review_level": "full"}, {"author": "mia", "group": "web", "review_level": "none"}]})
        self.assertEqual(problem, ("rules.1", "rule 1: a login or a group, not both"),
                         "a group's rule sits above a repo's")
        self.assertEqual((groups, rules), ({"web": ["mia", "lena"]}, [{"repo": "api", "review_level": "full"}]))
        self.assertEqual(api.review_rules({"groups": {"ops": ["ci[bot]", "not a login!"]}})[2],
                         ("groups.ops", "group ops: not a GitHub login: not a login!"))

    def test_a_rule_as_save_writes_it(self):
        self.assertEqual(api.review_rules({"rules": [{"author": " mia ", "suggest_conflicts": False, "group": ""}]}),
                         ({}, [{"author": "mia", "suggest_conflicts": False}], None), "its empty parts left out")
        self.assertEqual(api.review_rules({"rules": [{"author": "mia"}]})[2],
                         ("rules.0", "rule 1: set what it changes (review level, approval or conflicts)"))

    def test_the_page_checks_each_row_by_the_same_table(self):
        self.assertEqual(api.ROW_RULES["repo"]["match"], api.REPO_OK.pattern)
        self.assertEqual(api.ROW_RULES["group_empty"], {"rule": "group {}: add at least one login"})
        self.assertEqual(api.one_of([["a.b", "A"], ["c", "C"]]), r"^(a\.b|c)$")


if __name__ == "__main__":
    unittest.main()
