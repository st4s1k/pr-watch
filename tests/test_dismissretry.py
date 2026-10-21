"""A dismissal of a review that timed out (prwatch.dismiss_reviews): it checks whether it went through, and tries
once more when it did not. No sandbox: GitHub's calls patched."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import prwatch  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "octo"}
TIMEOUT = RuntimeError("gh api: timed out after 60 s")


def github(puts, state):
    """A gh whose dismissal answers `puts` in turn (an exception is raised) and whose review read says `state`."""
    answers, calls = list(puts), []

    def gh(host, *args, **kwargs):
        calls.append(args)
        if "PUT" in args:
            answer = answers.pop(0)
            if isinstance(answer, Exception):
                raise answer
            return answer
        return {"state": state}
    gh.calls = calls
    return gh


class DismissTimeout(unittest.TestCase):

    def dismiss(self, puts, state):
        gh = github(puts, state)
        with mock.patch.object(prwatch, "gh", gh):
            failures = prwatch.dismiss_reviews(API, 7, [{"id": 5}], "off")
        return failures, [call for call in gh.calls if "PUT" in call]

    def test_a_timeout_that_still_dismissed_the_review_is_no_failure(self):
        failures, puts = self.dismiss([TIMEOUT], "DISMISSED")
        self.assertEqual((failures, len(puts)), ([], 1))

    def test_a_timeout_that_dismissed_nothing_is_tried_again(self):
        failures, puts = self.dismiss([TIMEOUT, {}], "CHANGES_REQUESTED")
        self.assertEqual((failures, len(puts)), ([], 2))

    def test_a_second_timeout_with_the_lock_still_on_is_a_failure(self):
        failures, puts = self.dismiss([TIMEOUT, TIMEOUT], "CHANGES_REQUESTED")
        self.assertEqual(len(puts), 2)
        self.assertTrue(failures and failures[0].startswith("5: "))

    def test_another_failure_is_not_tried_again(self):
        failures, puts = self.dismiss([RuntimeError("gh api: HTTP 422: nope")], "CHANGES_REQUESTED")
        self.assertEqual((len(failures), len(puts)), (1, 1))


if __name__ == "__main__":
    unittest.main()
