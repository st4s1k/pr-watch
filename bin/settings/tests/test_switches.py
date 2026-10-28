"""The switches the pages, the panel and pr-watch-ctl.sh flip in config.json (bin/settings/switches.py): one
everywhere sets its key and keeps the rest; a repo's writes only off; a switch with none per repo, or an unknown repo,
stops. Plain functions: seconds. The command that flips them, prwatch.py set-auto-rebase …: tests/test_rebase.py."""
import os
import re
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from settings import api  # noqa: E402
from settings import switches, switchhelp  # noqa: E402


class Flip(unittest.TestCase):

    def test_a_switch_everywhere_sets_its_key_and_keeps_the_rest(self):
        raw = {"auto_review": {"enabled": True, "quiet_minutes": 5}}
        self.assertEqual(api.flip(raw, "set-auto-review", False), "Automatic review off")
        self.assertEqual(raw["auto_review"], {"enabled": False, "quiet_minutes": 5})
        self.assertTrue(api.flip(raw, "set-auto-rebase", True).startswith("Auto-rebase on. "))
        self.assertEqual(raw["auto_rebase"], {"on": True})

    def test_a_repo_s_switch_writes_only_off(self):
        raw = {"repos": [{"repo": "acme/api", "name": "api"}]}
        self.assertEqual(api.flip(raw, "set-auto-review", False, "api"), "Automatic review off for api")
        self.assertIs(raw["repos"][0]["auto_review"], False)
        self.assertEqual(api.flip(raw, "set-auto-review", True, "acme/api"), "Automatic review on for acme/api")
        self.assertNotIn("auto_review", raw["repos"][0], "on is not written")
        with self.assertRaisesRegex(SystemExit, "unknown repo web"):
            api.flip(raw, "set-auto-review", True, "web")
        with self.assertRaisesRegex(SystemExit, "Auto-merge has no switch per repo"):
            api.flip(raw, "set-auto-merge", True, "api")

    def test_the_actions_and_the_pages_names_for_them(self):
        self.assertEqual(sorted(api.SWITCH_ACTIONS), ["set-auto-fix", "set-auto-merge", "set-auto-push",
                                                      "set-auto-rebase", "set-auto-review", "set-mine-review",
                                                      "set-ticket-build", "set-ticket-full", "set-ticket-plan"])
        self.assertEqual(api.page_name("notify"), "Notifications", "settings.log's name of a page's flip")
        self.assertEqual(api.page_name("ticket-plan"), "Plan by itself")
        self.assertIsNone(api.page_name("run"))

    def test_the_log_line_names_the_table_s_name(self):
        raw = {}
        self.assertTrue(api.flip(raw, "set-auto-fix", True).startswith("Auto-fix on"))
        self.assertEqual(api.flip(raw, "set-auto-fix", False), "Auto-fix off")
        self.assertEqual(api.flip(raw, "set-mine-review", False), "Private review off")
        self.assertEqual(api.page_name("auto-merge"), "Auto-merge")
        self.assertEqual(api.page_name("mine-review"), "Private review")

    def test_my_tickets_switches_write_its_block(self):
        raw = {"tickets": {"at_once": 2}}
        self.assertTrue(api.flip(raw, "set-ticket-plan", True).startswith("Plan by itself on. "))
        self.assertEqual(api.flip(raw, "set-ticket-build", True),
                         "Build by itself on. A ready plan is built, with a test per criterion and a PR.")
        self.assertTrue(api.flip(raw, "set-ticket-full", True).startswith("Fully automatic on. "))
        self.assertEqual(raw, {"tickets": {"at_once": 2, "auto_plan": True, "auto_build": True, "auto_full": True}})
        with self.assertRaises(KeyError):
            api.flip(raw, "set-ticket-ready", False)

    def test_every_stepper_key_is_an_automation_row(self):
        """Settings › Automation turns the keys the steppers of My PRs and My tickets turn (one state, two places)."""
        with open(os.path.join(REPO, "dashboard", "ui", "automation", "automation.js"), encoding="utf-8") as source:
            ids = re.findall(r'"(\w+)"', re.search(r"const IDS = \[(.*?)\]", source.read(), re.S).group(1))
        rows = [switchhelp.row(switch_id).key for switch_id in ids]
        for action in ("set-auto-review", "set-auto-rebase", "set-auto-fix", "set-auto-push", "set-auto-merge",
                       "set-mine-review", "set-ticket-plan", "set-ticket-build", "set-ticket-full"):
            self.assertIn(switchhelp.row(switches.SWITCHES[action][0]).key, rows, action)
        self.assertEqual(len(rows), 17)


if __name__ == "__main__":
    unittest.main()
