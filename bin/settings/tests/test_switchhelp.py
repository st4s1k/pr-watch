"""The "?" after each switch's name (bin/settings/switchhelp.py): every switch's words say what on gives, what off
means and its default, the default read from config.json's defaults. Plain functions: seconds. The page carrying them
and every switch having its circle: tests/test_switchhelp.py."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from settings import api, defaults  # noqa: E402

IDS = ["auto_review", "notifications", "working_hours", "auto_rebase", "mine_review", "auto_fix", "auto_push",
       "auto_merge", "repo_auto_review", "pr_auto_fix", "pr_auto_push",   # Auto-rebase has no switch per repo
       "ticket_plan", "ticket_build", "ticket_full", "ticket_card_full"]   # My tickets' flow (bin/tickets/flow.py)


class Words(unittest.TestCase):
    def test_every_switch_says_what_on_gives_what_off_means_and_its_default(self):
        words = api.switch_words()
        self.assertEqual(list(words), IDS)
        for key, row in words.items():
            with self.subTest(switch=key):
                on, off, default = row["text"].split("\n")
                self.assertTrue(row["name"].strip())
                self.assertRegex(on, r"^On: [A-Z].{20,}\.$")
                self.assertRegex(off, r"^Off: [A-Z].{10,}\.$")
                self.assertIn(default, ("On by default.", "Off by default."))

    def test_the_default_is_the_config_s_or_the_switch_s_own(self):
        found = {key: row["text"].rsplit("\n", 1)[1] for key, row in api.switch_words().items()}
        self.assertEqual(found, {"auto_review": "On by default.", "notifications": "On by default.",
                                 "working_hours": "Off by default.", "auto_rebase": "Off by default.",
                                 "mine_review": "On by default.", "auto_fix": "On by default.", "auto_push": "On by default.",
                                 "auto_merge": "Off by default.", "repo_auto_review": "On by default.",
                                 "pr_auto_fix": "Off by default.", "pr_auto_push": "Off by default.",
                                 "ticket_plan": "Off by default.", "ticket_build": "Off by default.",
                                 "ticket_full": "Off by default.", "ticket_card_full": "Off by default."})

    def test_a_changed_default_changes_the_words(self):
        with mock.patch.dict(defaults.DEFAULTS, notifications=False), \
                mock.patch.dict(defaults.AUTO_DEFAULTS, enabled=False):
            words = api.switch_words()
        self.assertTrue(words["notifications"]["text"].endswith("\nOff by default."))
        self.assertTrue(words["auto_review"]["text"].endswith("\nOff by default."))


if __name__ == "__main__":
    unittest.main()
