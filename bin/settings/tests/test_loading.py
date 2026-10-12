"""config.json read and filled in (bin/settings/loading.py): a key left out, null or empty takes its default, each
feature's block comes from the host's settings point, a config that does not read says why and the last good one goes
on, and a check reads only the switches again. On the test kit, its config.json in the kit's folder
(PR_WATCH_CONFIG): seconds."""
import json
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settings import api  # noqa: E402
from kit import Kit  # noqa: E402

BLOCK = {"on": False, "method": "squash"}              # a feature's block, as it gives it on the settings point


class Loading(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.kit.on("settings", lambda: {"auto_merge": dict(BLOCK)})
        self.path = os.path.join(self.kit.folder, "config.json")
        named = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": self.path})
        named.start()
        self.addCleanup(named.stop)
        os.environ.pop("PR_WATCH_ANY_CONFIG", None)    # put back by the patch's stop

    def write(self, raw, suffix=""):
        with open(self.path + suffix, "w") as out:
            out.write(raw if isinstance(raw, str) else json.dumps(raw))

    def test_a_key_left_out_null_or_empty_takes_its_default_and_a_feature_its_block(self):
        config = api.expand(self.kit, {"me": "octo", "title": "", "check_interval": None, "_help": "a note",
                                       "auto_merge": {"on": True, "method": None}, "repos": [{"repo": "acme/api"}]})
        self.assertEqual((config["title"], config["check_interval"]), ("PR watch", 60))
        self.assertNotIn("_help", config)
        self.assertEqual(config["auto_merge"], {"on": True, "method": "squash"}, "its block from the settings point")
        self.assertEqual(config["auto_review"]["session_minutes"], 30)
        self.assertEqual(config["working_hours"], {"from": "08:00", "to": "19:00", "on": False}, "off: always working")
        self.assertEqual(config["auto_rebase"], {"on": False})
        self.assertFalse(config["state_dir"].startswith("~"), "a path is expanded")
        self.assertEqual(config["repos"], [{"repo": "acme/api", "name": "api", "host": "github.com", "me": "octo",
                                            "auto_review": True, "folder": None}])

    def test_the_working_hours_of_a_config_from_before_are_read(self):
        config = api.expand(self.kit, {"me": "octo", "auto_review": {"hours": {"from": "9:00", "to": "17:30"}}})
        self.assertEqual(config["working_hours"], {"from": "09:00", "to": "17:30", "on": True}, "saved: on")
        self.assertNotIn("hours", config["auto_review"])

    def test_it_reads_the_config_file_and_without_one_stops_unless_allowed(self):
        self.assertEqual(api.config_path(), self.path)
        with self.assertRaises(SystemExit):
            api.load(self.kit)
        self.assertEqual(api.load(self.kit, allow_missing=True)["me"], "", "the setup wizard: the defaults")
        self.assertIsNone(api.config_broken(self.kit), "none yet is not broken")
        self.write({"me": "octo", "repos": []})
        self.assertEqual(api.read_raw(), {"me": "octo", "repos": []})
        self.assertEqual(api.load(self.kit)["me"], "octo")
        self.assertEqual(api.settings_or_defaults(self.kit)["auto_merge"], BLOCK)

    def test_one_that_does_not_read_says_why_and_the_last_good_one_goes_on(self):
        self.write("{ nope")
        self.assertTrue(api.config_broken(self.kit).startswith("config.json does not parse: line 1: "))
        with self.assertRaises(ValueError):
            api.load(self.kit)
        self.assertEqual(api.last_good(self.kit)["me"], "", "no backup: the defaults")
        self.write({"me": "before", "repos": []}, ".bak")
        self.assertEqual(api.last_good(self.kit)["me"], "before")
        self.assertEqual(api.settings_or_defaults(self.kit)["me"], "before", "reporting still works")
        with mock.patch.dict(os.environ, {"PR_WATCH_ANY_CONFIG": "1"}):
            self.assertEqual(api.load(self.kit)["me"], "before", "the uninstall goes on with it")
        self.write("[]")
        self.assertEqual(api.config_broken(self.kit), "config.json is not a JSON object")

    def test_a_check_reads_the_switches_again_and_keeps_the_rest(self):
        self.write({"me": "octo", "review_level": "full", "repos": [{"repo": "acme/api"}, {"repo": "acme/web"}]})
        config = api.load(self.kit)
        self.write({"me": "other", "review_level": "comments", "rules": [{"author": "mia", "review_level": "none"}],
                    "repos": [{"repo": "acme/api", "auto_review": False}]})
        fresh, api_repo = api.reread(self.kit, config, config["repos"][0])
        self.assertEqual((fresh["review_level"], fresh["rules"]),
                         ("comments", [{"author": "mia", "review_level": "none"}]))
        self.assertEqual((fresh["me"], fresh["state_dir"]), ("octo", config["state_dir"]),
                         "the rest as the check began")
        self.assertEqual([entry["name"] for entry in fresh["repos"]], ["api"], "web is no longer watched")
        self.assertIs(api_repo["auto_review"], False)
        self.assertIsNone(api.reread(self.kit, config, config["repos"][1])[1])
        os.remove(self.path)
        self.assertEqual(api.reread(self.kit, config)["review_level"], "full", "gone: as it was")


if __name__ == "__main__":
    unittest.main()
