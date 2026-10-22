"""A review of someone else's PR never asks about its description, empty or not; a merge risk the description leaves
out is raised as itself. Your own PRs keep their private review's reading of it. The maintainer, 2026-10-13, on an
ask for an empty description: "since when it's so important that a PR has a description, that we are reviewing?".
No sandbox: the skill's text and the full review's prompt as plain functions build it."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
from reviews import fullreview  # noqa: E402

CONFIG = {"tickets_dir": "/t", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
ASKS = ("ask on the description", "asks on the description", "on the description and the title")


def skill():
    with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md")) as source:
        return " ".join(source.read().split())


class OthersPRs(unittest.TestCase):

    def test_the_skill_never_asks_about_the_description_and_raises_a_merge_risk_as_itself(self):
        text = skill()
        for words in ASKS:
            with self.subTest(words=words):
                self.assertNotIn(words, text.lower())
        self.assertIn("**Someone else's PR: its description is not reviewed.** Never an ask about it, empty or not: "
                      "no thread, no ask in the triage note, no \"(description)\" finding in the record; also on a "
                      "recheck.", text)
        self.assertIn("What it should have warned about is raised as itself when it is a real merge risk: a thread "
                      "on the line that makes it, or, with no line, an ask in the note", text)
        self.assertIn("`**Triage — head \\`abc1234\\`.** One ask on the title.`", text, "the title's ask stays")
        self.assertIn("one on the PR's title marked \"(title)\"; none on its description (§4)", text, "the record")
        self.assertIn("never `request` for asks on the title alone", text, "the checklist's verdict")

    def test_the_full_reviews_prompt_asks_nothing_about_the_description(self):
        for flag in ("", fullreview.flag({"full": True})):
            prompt = " ".join(background.prompt_of(CONFIG, API, 203, "s1", "/own", "/h", flag).split()).lower()
            for words in ASKS:
                with self.subTest(flag=flag, words=words):
                    self.assertNotIn(words, prompt)


class YourOwnPRs(unittest.TestCase):

    def test_the_private_review_still_reads_the_description_against_the_code(self):
        text = skill()
        private = text[text.index("## Private mode"):text.index("## The review advises")]
        self.assertIn("Minor: a description that misstates the code, the tests or the merge risk.", private)
        self.assertIn("`\"where\": \"description\"` (or `\"title\"`) in place of `file` and `line`", private)
        self.assertIn("Your own PR (private mode) is the exception: its review still reads the description against "
                      "the code", text)


if __name__ == "__main__":
    unittest.main()
