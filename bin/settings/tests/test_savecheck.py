"""Save's check of every field (bin/settings/savecheck.py, fields.py): a field left out takes its default, a wrong one
says its rule, and what other parts keep comes from them (SaveParts: their rules, automatic review's settings, the
update branch, GitHub), GitHub asked only once the shape is right. On the test kit, the other parts stand-ins: seconds.
Save itself, with the top's parts (bin/setup.py validate()): tests/test_decisions.py, test_reviewmodels.py, …"""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settings import api  # noqa: E402
from kit import Kit  # noqa: E402

MERGE_RULE = {"match": "^(squash|merge)$", "rule": "Squash or Merge"}   # a rule another part keeps
NO_BRANCH = "no such branch here yet"


class Save(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.kit.on("settings", lambda: {"errors": {"still_failing_minutes": 30},
                                         "auto_merge": {"on": False, "method": "squash"}})
        self.calls, self.github = [], {}
        self.parts = api.SaveParts(
            rules=dict(api.FIELDS, **{"auto_merge.method": MERGE_RULE}),
            auto_review=lambda raw, given, number, check: self.calls.append("auto_review") or {
                "on": bool(given("on", raw.get("auto_review") or {}, {"on": True}))},
            branch=lambda config: self.calls.append(("branch", config["update_branch"])) or (
                NO_BRANCH if config["update_branch"] != "main" else None),
            github=lambda clean: self.calls.append("github") or dict(self.github))
        self.base = {"me": "octo", "repos": [{"repo": "acme/api"}], "state_dir": self.kit.state_dir,
                     "tickets_dir": self.kit.folder}

    def check(self, remote=False, **more):
        return api.validate(self.kit, self.parts, dict(self.base, **more), remote)

    def test_save_keeps_each_switch_as_on(self):
        errors, clean = self.check(notifications=False, auto_approve=True, suggest_conflicts=False,
                                   investigate_checks=False, auto_review={"enabled": False})
        self.assertEqual(errors, {})
        self.assertEqual({key: clean[key] for key in ("notifications", "auto_approve", "suggest_conflicts",
                                                      "investigate_checks")},
                         {"notifications": {"on": False}, "auto_approve": {"on": True},
                          "suggest_conflicts": {"on": False}, "investigate_checks": {"on": False}})
        self.assertIs(clean["auto_review"]["on"], False)
        errors, clean = self.check()
        self.assertEqual((clean["notifications"], clean["suggest_conflicts"]), ({"on": True}, {"on": True}),
                         "left out: the default")

    def test_keep_logs_for_is_kept_and_holds_to_1_to_90(self):
        errors, clean = self.check(keep_logs_days=14)
        self.assertEqual((errors, clean["keep_logs_days"]), ({}, 14))
        self.assertEqual(self.check()[1]["keep_logs_days"], 7)
        for wrong in (0, 91):
            errors, _ = self.check(keep_logs_days=wrong)
            self.assertEqual(errors["keep_logs_days"], "a whole number of days from 1 to 90")

    def test_a_field_left_out_takes_its_default_and_each_part_gives_what_it_keeps(self):
        errors, clean = self.check()
        self.assertEqual(errors, {})
        self.assertEqual((clean["check_interval"], clean["review_level"], clean["auto_push"]),
                         (60, "comments", {"on": True}), "Comments only: an approval needs a rule someone wrote")
        self.assertEqual(clean["auto_fix"], {"on": True}, "a new install: Enable Auto-fix on")
        self.assertEqual(clean["working_hours"], {"on": False, "from": "08:00", "to": "19:00"})
        self.assertEqual(clean["errors"], {"still_failing_minutes": 30}, "its default from the host's settings point")
        self.assertEqual(clean["auto_review"], {"on": True}, "automatic review's settings: the part's")
        self.assertEqual(clean["repos"], [{"repo": "acme/api", "name": "api"}])
        self.assertEqual(self.calls, ["auto_review"], "no branch to look for, GitHub not asked")

    def test_enable_auto_fix_is_kept_and_the_old_new_prs_key_is_dropped(self):
        _, clean = self.check(auto_fix={"on": True, "new_prs": False})
        self.assertEqual(clean["auto_fix"], {"on": True}, "New PRs start with Fix on is gone: a ticket's Start says")
        _, clean = self.check(auto_fix={"on": False})
        self.assertEqual(clean["auto_fix"], {"on": False})

    def test_a_wrong_field_says_its_rule_and_github_is_asked_only_once_the_shape_is_right(self):
        errors, _ = self.check(remote=True, me="", check_interval=10, repos=[])
        self.assertEqual(errors, {"me": "required", "check_interval": "at least 30 seconds, or Manual",
                                  "repos": "add at least one repo"})
        self.assertNotIn("github", self.calls)
        self.github = {"me": "gh is logged in as someone else"}
        self.assertEqual(self.check(remote=True)[0], self.github)
        self.assertIn("github", self.calls)

    def test_a_rule_another_part_keeps_is_checked_like_the_settings_own(self):
        self.assertEqual(self.check(auto_merge={"method": "rebase"})[0], {"auto_merge.method": "Squash or Merge"})
        self.assertEqual(self.check(auto_merge={"method": "merge"})[0], {})

    def test_a_feature_s_whole_numbers_take_its_defaults_and_say_their_rules(self):
        self.kit.on("settings", lambda: {"tickets": {"auto_plan": False, "most_open": 3, "at_once": 1}})
        self.parts = self.parts._replace(rules=dict(self.parts.rules, **{
            "tickets.most_open": {"least": 0, "rule": "a whole number of 0 or more"},
            "tickets.at_once": {"least": 1, "most": 4, "rule": "a whole number from 1 to 4"}}))
        errors, clean = self.check()
        self.assertEqual(errors, {})
        self.assertEqual(clean["tickets"], {"auto_plan": False, "most_open": 3, "at_once": 1},
                         "left out: the block's defaults, every key")
        errors, clean = self.check(tickets={"auto_plan": True, "most_open": "5", "at_once": 2})
        self.assertEqual(errors, {})
        self.assertEqual(clean["tickets"], {"auto_plan": True, "most_open": 5, "at_once": 2},
                         "the switches kept, the numbers whole")
        self.assertEqual(self.check(tickets={"most_open": -1, "at_once": 5})[0],
                         {"tickets.most_open": "a whole number of 0 or more",
                          "tickets.at_once": "a whole number from 1 to 4"})
        self.assertEqual(self.check()[1]["auto_merge"], {"on": False, "method": "squash"},
                         "a block with no whole number is left as it is")

    def test_a_key_its_block_no_longer_has_is_read_and_dropped_at_save(self):
        self.kit.on("settings", lambda: {"tickets": {"auto_build": False, "at_once": 1}})
        self.parts = self.parts._replace(rules=dict(self.parts.rules, **{
            "tickets.at_once": {"least": 1, "most": 4, "rule": "a whole number from 1 to 4"}}))
        errors, clean = self.check(tickets={"auto_build": True, "most_open": 3, "at_once": 2})
        self.assertEqual((errors, clean["tickets"]), ({}, {"auto_build": True, "at_once": 2}),
                         "Build's points cap, gone since: no error, not saved")

    def test_the_update_branch_is_the_part_s_to_judge(self):
        errors, clean = self.check(update_branch="release/x")
        self.assertEqual(errors, {"update_branch": NO_BRANCH})
        self.assertIn(("branch", "release/x"), self.calls)
        self.assertEqual(self.check(update_branch="main")[0], {})
        self.assertEqual(self.check(update_branch="no spaces")[0],
                         {"update_branch": "a branch name, e.g. main or origin/main"},
                         "its own rule first: the part is not asked")


class Fields(unittest.TestCase):

    def test_each_of_the_settings_own_fields_says_its_rule(self):
        self.assertIsNone(api.broken("check_interval", 0), "0: Manual")
        self.assertIsNone(api.broken("check_interval", "45"))
        self.assertEqual(api.broken("check_interval", 10), "at least 30 seconds, or Manual")
        self.assertEqual(api.broken("working_hours.from", "25:00"), api.HOURS_RULE)
        self.assertEqual(api.broken("auto_review.at_once.prs", api.AT_ONCE_MOST + 1),
                         f"a whole number from 1 to {api.AT_ONCE_MOST}")
        self.assertEqual(api.FIELDS["review_level"]["choices"],
                         [["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]],
                         "its Only when you ask: the switch off")
        self.assertFalse({"auto_review.when_busy", "auto_merge.method"} & set(api.FIELDS),
                         "the rules other parts keep come from them (bin/setup.py RULES)")


if __name__ == "__main__":
    unittest.main()
