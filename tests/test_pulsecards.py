"""The cards keep who reviewed each PR, yours too, for the pulse (bin/pulse/: its log of what moved): each person's
latest review of each kind, its commit and when, from the reviews the cards' read reads (bin/cardread.py). A failed
read of your PR's reviews leaves your card as it is. No sandbox: plain functions, GitHub answered in the test."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
import cardread  # noqa: E402
import test_minechecks  # noqa: E402
from pulse import record  # noqa: E402


def review(login, state, commit="a" * 40):
    return {"id": 1, "user": {"login": login}, "state": state, "commit_id": commit, "body": "",
            "submitted_at": "2026-10-08T10:00:00Z"}


class GitHub(test_minechecks.GitHub):
    """james's PR #4 and your #5, each with its reviews; one PR's read of them may fail."""

    def __init__(self):
        super().__init__()
        self.reviews, self.failing = {4: [review("me", "APPROVED")], 5: [review("james", "APPROVED")]}, set()

    def gh(self, host, *args, timeout=None):
        if args[0] == "api" and "/reviews" in args[1]:
            number = int(args[1].split("/pulls/")[1].split("/")[0])
            if number in self.failing:
                raise RuntimeError("HTTP 502: Bad Gateway")
            return self.reviews[number]
        return super().gh(host, *args, timeout=timeout)


class PulseCards(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.github = GitHub()

    def read(self):
        with mock.patch.object(cardread, "gh", self.github.gh), \
                mock.patch.object(cardread.behind, "lacks", lambda *args: {}), \
                mock.patch.multiple(cardread.authors, name=lambda state_dir, host, author: author["login"],
                                    remember=lambda state_dir, name, prs: None):
            return cardread.read_one(test_minechecks.API, {}, None, self.folder)

    def test_others_and_your_cards_keep_who_approved_them(self):
        cards = self.read()
        approved = {"approved": {"commit": "aaaaaaa", "at": "2026-10-08T10:00:00Z"}}
        self.assertEqual(cards["prs"][0]["verdicts"], {"me": approved})
        self.assertEqual(cards["mine"][0]["verdicts"], {"james": approved})

    def test_a_failed_read_of_your_prs_reviews_leaves_your_card(self):
        self.github.failing.add(5)
        cards = self.read()
        self.assertEqual((cards["error"], cards["mine"][0]["number"], cards["mine"][0]["verdicts"]), (None, 5, {}))

    def test_the_pulse_reads_the_file_the_cards_are_written_to(self):
        self.assertEqual(record.CARDS, cardread.FILE)


if __name__ == "__main__":
    unittest.main()
