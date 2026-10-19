"""`pr-watch-ctl.sh open <repo> <pr>` (bin/openlist.py): a session reads its PR's open findings, teammates' comments and
handed changes word for word, read only. Seen 2026-10-19: a fix session could not read h1-h3 because the messages that
carried them had timed out, closed them against a summary, and the summary of h2 was a guess. Fixtures as
tests/test_sessionprotocol.py's."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_sessionprotocol as base  # noqa: E402
import openlist  # noqa: E402
from handed import api as handed  # noqa: E402
from guard import ctlcall  # noqa: E402
import fixtools  # noqa: E402


class OpenList(base.Setup):

    def listing(self, name="API-12"):
        return openlist.listing(self.config, "api", 199, base.who(name))

    def test_one_finding_one_comment_and_one_handed_change_print_in_full(self):
        self.told(["f1", "f2"])
        self.comment(base.T0 + 5 * base.MIN)
        handed.add(self.config["state_dir"], "api", 199, "Rename the retry limit to max_tries in every caller.",
                   "", "API-7", "2026-10-08T15:00:00Z")
        code, said = self.listing()
        self.assertEqual(code, 0, said)
        for text in ("f1", "The retry never stops.", "f2", "The connection leaks.", "c14701", "lena",
                     "Keep the old name here.", "h1", "API-7", "Rename the retry limit to max_tries in every caller."):
            self.assertIn(text, said)

    def test_a_settled_finding_and_a_done_change_are_not_listed(self):
        self.told(["f1", "f2"])
        self.review["findings"][0]["mark"] = "done"
        self.keep_review()
        handed.add(self.config["state_dir"], "api", 199, "One.", "", "API-7", "2026-10-08T15:00:00Z")
        handed.mark(self.config["state_dir"], "api", 199, "h1", did="done")
        code, said = self.listing()
        self.assertEqual(code, 0, said)
        self.assertNotIn("The retry never stops.", said)
        self.assertNotIn("One.", said)
        self.assertIn("The connection leaks.", said)

    def test_it_writes_nothing(self):
        self.told(["f1"])
        before = open(os.path.join(self.config["state_dir"], "talk.json")).read()
        self.listing()
        self.assertEqual(open(os.path.join(self.config["state_dir"], "talk.json")).read(), before)

    def test_a_session_PR_Watch_did_not_tell_about_the_PR_is_refused(self):
        self.told(["f1"])
        code, said = self.listing("API-7")
        self.assertEqual(code, 1)
        self.assertNotIn("The retry never stops.", said)
        self.assertEqual(openlist.listing(self.config, "api", 199, None)[0], 1, "a terminal reads nothing")

    def test_a_fix_session_s_guard_and_list_pass_open(self):
        self.assertIn("open", fixtools.CTL_WORDS)
        self.assertEqual(ctlcall.refusal(["pr-watch-ctl.sh", "open"], fixtools.CTL_WORDS), "")


if __name__ == "__main__":
    unittest.main()
