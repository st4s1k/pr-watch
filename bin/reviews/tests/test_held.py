"""The held record of a review pass (bin/reviews/held.py): why a pass waits and until when, kept once per pass in
background/held.json. Two holds with different ends: the pass waits until the later and its card names that one; a
hold that is over holds nothing; the two files it replaces are folded in once. Seconds."""
import os
import sys
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from reviews import held, heldcard, records  # noqa: E402

NOW = datetime(2026, 10, 15, 9, 0, tzinfo=timezone.utc)
SOON, LATER = "2026-10-15T10:00:00Z", "2026-10-15T14:00:00Z"


class Held(unittest.TestCase):

    def setUp(self):
        kit = Kit()
        self.addCleanup(kit.close)
        self.config = kit.config()

    def test_two_holds_with_different_ends_the_pass_waits_until_the_later_and_names_it(self):
        held.hold(self.config, "api#7", "usage", SOON, NOW, limit="week budget")
        held.hold(self.config, held.EVERY, "limit", LATER, NOW)
        found = held.in_force(self.config, "api#7", NOW)
        self.assertEqual((found["reason"], found["until"]), ("limit", LATER))
        held.hold(self.config, "api#7", "usage", "2026-10-15T20:00:00Z", NOW, limit="week budget")
        found = held.in_force(self.config, "api#7", NOW)
        self.assertEqual((found["reason"], found["until"], found["limit"]), ("usage", "2026-10-15T20:00:00Z",
                                                                             "week budget"))
        self.assertEqual(held.in_force(self.config, "api#8", NOW)["reason"], "limit", "the plan's limit holds every pass")

    def test_the_card_names_the_hold_in_force(self):
        held.hold(self.config, "api#7", "usage", LATER, NOW, limit="5 h window")
        held.hold(self.config, held.EVERY, "limit", SOON, NOW)
        self.assertEqual(heldcard.of(self.config, "api#7", NOW),
                         {"usageWait": {"limit": "5 h window", "until": LATER,
                                        "prompt": "Use the pr-review skill on api PR 7"}})
        self.assertEqual(heldcard.of(self.config, "api#8", NOW), {"planUntil": SOON})
        self.assertEqual(heldcard.of(self.config, "api#7", NOW + timedelta(hours=6)), {}, "both are over")

    def test_a_hold_that_is_over_holds_nothing_and_a_released_one_goes(self):
        held.hold(self.config, "api#7", "usage", SOON, NOW, limit="5 h window")
        self.assertIsNotNone(held.in_force(self.config, "api#7", NOW))
        self.assertIsNone(held.in_force(self.config, "api#7", NOW + timedelta(hours=1)), "its time is over")
        held.hold(self.config, "api#7", "usage", LATER, NOW, limit="5 h window")
        self.assertEqual(held.end(self.config, "api#7", "usage")["until"], LATER)
        self.assertIsNone(held.in_force(self.config, "api#7", NOW))
        self.assertIsNone(held.end(self.config, "api#7", "usage"), "nothing left to end")

    def test_a_hold_keeps_its_since_when_it_is_set_again(self):
        held.hold(self.config, "api#7", "usage", SOON, NOW, limit="5 h window")
        held.hold(self.config, "api#7", "usage", LATER, NOW + timedelta(minutes=5), limit="5 h window")
        self.assertEqual(held.get(self.config, "api#7", "usage")["since"], "2026-10-15T09:00:00Z")

    def test_the_longest_hold_keeps_the_later_end(self):
        held.hold(self.config, held.EVERY, "limit", LATER, NOW, longest=True)
        before = held.hold(self.config, held.EVERY, "limit", SOON, NOW, longest=True)
        self.assertEqual(before["until"], LATER)
        self.assertEqual(held.get(self.config, held.EVERY, "limit")["until"], LATER)

    def test_the_two_files_it_replaces_are_folded_in_once(self):
        files.write_json(records.home(self.config, "usageheld.json"),
                         {"api#7": {"limit": "week budget", "until": LATER, "private": True}})
        files.write_json(records.home(self.config, "planlimit.json"), {"until": SOON})
        self.assertEqual(held.get(self.config, "api#7", "usage")["limit"], "week budget")
        self.assertTrue(held.get(self.config, "api#7", "usage")["private"])
        self.assertEqual(held.get(self.config, held.EVERY, "limit")["until"], SOON)
        for old in ("usageheld.json", "planlimit.json"):
            self.assertFalse(os.path.exists(records.home(self.config, old)), old)


if __name__ == "__main__":
    unittest.main()
