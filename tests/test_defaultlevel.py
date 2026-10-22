"""PR Watch's default review is Comments only: an approval needs a rule someone chose to write (DECISIONS.md, "A
review approves only where someone chose Full review"). The maintainer, 2026-10-12: "approves are a privilege, a
conscious decision, may be even risky". No sandbox: plain functions of a config, nothing written."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from reviews import passverdict  # noqa: E402
from settings import api as settings_api  # noqa: E402
from test_rules import config, repo  # noqa: E402
from updates import notes  # noqa: E402

WHATS_NEW = ("Reviews now leave comments only by default. To let PR Watch approve, add a rule for a repo or a person "
             "with Full review, or set the last rule to Full review.")


class DefaultLevel(unittest.TestCase):

    def test_a_config_that_never_set_it_reviews_with_comments_only_and_never_approves(self):
        self.assertEqual(settings_api.DEFAULTS["review_level"], "comments")
        cfg = config(review_level=None, auto_approve=True)
        for name in ("api", "auth", "platform"):
            for author in ("zed", "dan", None):
                with self.subTest(repo=name, author=author):
                    settings = settings_api.pr_settings(cfg, repo(cfg, name), author)
                    self.assertEqual((settings["review_level"], settings["pass_level"], settings["why"]["review_level"]),
                                     ("comments", "comments", "global"))
                    self.assertTrue(settings[settings_api.AUTO], "Comments only still starts its reviews by itself")
                    self.assertNotIn("--verdict approve", passverdict.line(settings))
        self.assertEqual({cell["text"] for row in settings_api.rules_table(cfg)["grid"]["cells"] for cell in row},
                         {"Comments only"}, "Effective settings: anyone else gets Comments only")
        off = config(review_level=None, enabled=False)
        self.assertEqual(settings_api.pr_settings(off, repo(off, "api"), "zed")["pass_level"], "comments",
                         "with Automatic review off, Review now runs Comments only too")

    def test_a_config_that_set_full_review_keeps_it(self):
        cfg = config(review_level="full", auto_approve=True)
        settings = settings_api.pr_settings(cfg, repo(cfg, "api"), "zed")
        self.assertEqual(settings["review_level"], "full")
        self.assertIn("--verdict approve", passverdict.line(settings))
        self.assertIn("full", [value for value, _ in settings_api.FIELDS["review_level"]["choices"]],
                      "the last rule still offers Full review")

    def test_a_full_review_rule_on_a_repo_or_a_login_still_wins(self):
        cfg = config([{"repo": "auth", "review_level": "full"}, {"author": "mia", "review_level": "full"}],
                     review_level=None, auto_approve=True)
        said = {(name, author): settings_api.pr_settings(cfg, repo(cfg, name), author) for name, author in
                (("auth", "zed"), ("api", "mia"), ("api", "zed"))}
        self.assertEqual({key: (one["review_level"], one["why"]["review_level"]) for key, one in said.items()},
                         {("auth", "zed"): ("full", "auth"), ("api", "mia"): ("full", "mia"),
                          ("api", "zed"): ("comments", "global")})
        self.assertIn("--verdict approve", passverdict.line(said[("auth", "zed")]))

    def test_whats_new_says_it_in_one_line(self):
        with open(os.path.join(REPO, "CHANGELOG.md")) as source:
            lines = [line for entry in notes.sections(source.read()) for part in entry["parts"] for line in part["lines"]]
        self.assertTrue(any(WHATS_NEW in line for line in lines), "the update's What's new says it in one bullet")


if __name__ == "__main__":
    unittest.main()
