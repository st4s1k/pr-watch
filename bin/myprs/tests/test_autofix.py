"""Each PR's own Auto-fix (bin/myprs/autofix.py), shown on its My PRs card while Enable Auto-fix is on. The maintainer:
"autofix should be per PR ... so that I would have some time to review the findings, maybe make some decisions on
some of them, dismiss some of them", then "the button on the card should say Auto-fix", "can be a toggle". On the
test kit: its state folder. Seconds."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from myprs import api, autofix  # noqa: E402
from kit import Kit  # noqa: E402


class PerPr(unittest.TestCase):

    def setUp(self):
        kit = Kit(config={"auto_fix": {"on": True}, "repos": []})
        self.addCleanup(kit.close)
        self.config = kit.config()

    def settings_log(self):
        path = os.path.join(self.config["state_dir"], "settings.log")
        return open(path).read() if os.path.exists(path) else ""

    def test_enable_auto_fix_is_off_unless_turned_on(self):
        self.assertTrue(api.auto_fix_enabled(self.config))
        for off in ({}, {"auto_fix": {}}, {"auto_fix": {"on": "yes"}}, {"auto_fix": None}):
            self.assertFalse(api.auto_fix_enabled(off), off)

    def test_off_by_default_and_no_switch_while_enable_auto_fix_is_off(self):
        self.assertEqual(api.auto_fix_switch(self.config, "api", 199), {"on": False}, "off until you turn it on")
        self.assertFalse(api.auto_fix_on(self.config, "api", 199))
        api.put_auto_fix(self.config, "api", 199, True, "test")
        self.config["auto_fix"] = {"on": False}
        self.assertIsNone(api.auto_fix_switch(self.config, "api", 199), "no switch on the card")
        self.assertFalse(api.auto_fix_on(self.config, "api", 199),
                         "Enable Auto-fix off: nothing by itself, whatever the PR's")

    def test_a_flip_is_kept_per_pr_in_the_state_folder_and_said_once_in_settings_log(self):
        self.assertTrue(api.put_auto_fix(self.config, "api", 199, True, "dashboard: its My PRs card"))
        self.assertFalse(api.put_auto_fix(self.config, "api", 199, True, "dashboard: its My PRs card"), "on already")
        self.assertTrue(api.auto_fix_on(self.config, "api", 199))
        self.assertFalse(api.auto_fix_on(self.config, "api", 72), "another PR stays off")
        self.assertFalse(api.auto_fix_on(self.config, "web", 199), "the same number in another repo too")
        with open(autofix.path(self.config)) as source:
            self.assertEqual(json.load(source), {"api#199": True})
        self.assertTrue(api.put_auto_fix(self.config, "api", 199, False, "dashboard: its My PRs card"))
        with open(autofix.path(self.config)) as source:
            self.assertEqual(json.load(source), {}, "off is the default: nothing kept")
        lines = [line.split(" ", 1)[1] for line in self.settings_log().splitlines()]
        self.assertEqual(lines, ["config changed: auto_fix of api #199: false → true (dashboard: its My PRs card)",
                                 "config changed: auto_fix of api #199: true → false (dashboard: its My PRs card)"])

    def test_a_pr_merged_or_closed_loses_its_switch_and_the_others_keep_theirs(self):
        api.put_auto_fix(self.config, "api", 199, True, "test")
        api.put_auto_fix(self.config, "web", 77, True, "test")
        api.drop_auto_fixes(self.config, ["api#199", "api#5"])
        self.assertEqual(api.auto_fixes(self.config), {"web#77": True})

    def test_a_file_that_does_not_parse_is_all_off(self):
        with open(autofix.path(self.config), "w") as out:
            out.write("{not json")
        self.assertEqual(api.auto_fixes(self.config), {})
        self.assertFalse(api.auto_fix_on(self.config, "api", 199))


if __name__ == "__main__":
    unittest.main()
