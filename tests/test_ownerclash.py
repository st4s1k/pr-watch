"""An error the moment two parts disagree about who owns a PR's next step (bin/ownerclash.py, source "state machine"):
the card says "you" while the fix session runs, a handed change names a command the session is not lent, and the
guard keeps a base PR Watch rebased onto after the rebase was handed away. One error per clash, once, and it clears
when the parts agree. On the test kit; seconds."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
from core import files  # noqa: E402
from guard import api as guard  # noqa: E402
from handed import api as handed  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import ownerclash  # noqa: E402
import selfreview  # noqa: E402
from kit import Kit  # noqa: E402

SESSION, FIXING = "s-108", "Fixing #108"
REBASE = "git rebase --onto 1a2b3c4 5d6e7f8"
TELLING = {"tell": {"state": "telling", "told": {"status": "not delivered"}}}
STARTED = {"pr": "api#108", "state": "started", "session": SESSION, "name": FIXING}


class Clash(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config, self.state = dict(self.kit.config(), repos=[]), self.kit.state_dir
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 108)), exist_ok=True)
        files.write_json(selfreview.record_path(self.config, "api", 108), {"branch": "fix-108"})
        devstart.change(self.config, "ABC-1 in api", STARTED)

    def reported(self):
        return [call for call in self.kit.reported if call[0] == "report"]

    def recovered(self):
        return [call for call in self.kit.reported if call[0] == "recovered"]

    def hand(self, what=REBASE):
        return handed.add(self.state, "api", 108, what, "", "ABC-1 session", "2026-10-20T08:00:00Z")

    def lend(self, commands, bases=None):
        path = devhands.grants_path(self.config, SESSION)
        files.write_json(path, {guard.ALLOW: {"api#108": {"folder": "/w", "commands": commands}} if commands else {},
                                **({guard.BASES: bases} if bases else {})})

    def card(self, fixer, number=108, thread=TELLING):
        """One build of the cards of api: its clashes reported, as dashboard/mine.py does."""
        clashes = ownerclash.card_clashes(self.config, "api", number, fixer, thread, ownerclash.fix_sessions(self.config))
        ownerclash.report_cards(self.kit, self.config, clashes, ["api"])

    def test_card_you_while_the_fix_session_runs_is_one_error_once(self):
        self.assertEqual(ownerclash.fix_sessions(self.config), {"api#108": FIXING})
        for _ in range(2):
            self.card("you")
        self.assertEqual(len(self.reported()), 1)
        source, severity, words = self.reported()[0][1][:3]
        self.assertEqual((source, severity), ("state machine", "warning"))
        self.assertEqual(words, "api#108: the card says you own the next step, but its fix session Fixing #108 runs "
                                "on it")
        self.card("Fixing #108")
        self.assertEqual(len(self.recovered()), 1)
        self.card("you")                                # a new clash after it was gone
        self.assertEqual(len(self.reported()), 2)

    def test_a_clash_of_a_pr_that_is_gone_from_the_cards_clears(self):
        self.card("you")
        ownerclash.report_cards(self.kit, self.config, [], ["api"])     # api#108 merged: no card for it now
        self.assertEqual(len(self.recovered()), 1)

    def test_a_card_that_names_the_session_or_asks_nothing_is_no_clash(self):
        self.card("ABC-1")
        self.card("you", 109)                           # no fix session on that PR
        self.card("you", thread={})                     # a session stays on the PR until it merges: nothing is open
        self.card("you", thread={"tell": {"state": "held"}})            # the message waits for your approval
        self.card("you", thread={"tell": {"state": "telling", "told": {"status": "held"}}})
        self.assertEqual(self.reported(), [])

    def test_a_hand_not_lent_is_one_error(self):
        self.hand()
        self.lend([])
        for _ in range(2):
            ownerclash.check(self.kit, self.config)
        self.assertEqual(len(self.reported()), 1)
        self.assertEqual(self.reported()[0][1][2], "api#108: h1 hands Fixing #108 a command it is not lent: "
                                                   "git rebase --onto 1a2b3c4 5d6e7f8")
        self.lend([["git", "rebase", "--onto", "1a2b3c4", "5d6e7f8"], ["git", "rebase", "--continue"],
                   ["git", "rebase", "--abort"]])
        ownerclash.check(self.kit, self.config)
        self.assertEqual(len(self.recovered()), 1)

    def test_a_base_kept_after_a_rebase_hand_is_one_error(self):
        self.hand()
        self.lend([["git", "rebase", "--onto", "1a2b3c4", "5d6e7f8"], ["git", "rebase", "--continue"],
                   ["git", "rebase", "--abort"]], bases={"fix-108": "1778664aaaa"})
        for _ in range(2):
            ownerclash.check(self.kit, self.config)
        self.assertEqual([call[1][2] for call in self.reported()],
                         ["api#108: h1 hands the rebase to Fixing #108, but the guard still holds base 1778664 PR "
                          "Watch rebased onto"])

    def test_a_base_of_another_prs_branch_is_no_clash(self):
        self.hand()
        self.lend([["git", "rebase", "--onto", "1a2b3c4", "5d6e7f8"], ["git", "rebase", "--continue"],
                   ["git", "rebase", "--abort"]], bases={"fix-107": "1778664aaaa"})
        ownerclash.check(self.kit, self.config)
        self.assertEqual(self.reported(), [])

    def test_a_hand_that_is_done_or_asks_for_no_command_is_no_clash(self):
        self.hand("Please rename the variable in Foo.")
        done = self.hand()
        handed.done(self.state, "api", 108, done, "did it", "2026-10-20T08:05:00Z", "abc")
        self.lend([])
        ownerclash.check(self.kit, self.config)
        self.assertEqual(self.reported(), [])


if __name__ == "__main__":
    unittest.main()
