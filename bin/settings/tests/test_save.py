"""Save itself (bin/settings/save.py): config.json written in one step, each change in settings.log with who made it,
then the host's save.done point; the keys compared as the features read them (the save.compare point). On the test
kit, its config.json in the kit's folder (PR_WATCH_CONFIG): seconds. The changes' words: tests/test_decisions.py."""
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


class Save(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.path = os.path.join(self.kit.folder, "config.json")
        named = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": self.path})
        named.start()
        self.addCleanup(named.stop)
        os.environ.pop("PR_WATCH_ANY_CONFIG", None)    # put back by the patch's stop
        self.old = {"me": "octo", "state_dir": self.kit.state_dir, "check_interval": 60, "repos": []}
        self.write(self.old)
        self.done = []
        self.kit.on("save.done", lambda config, changed: self.done.append((config, changed)))

    def write(self, raw, suffix=""):
        with open(self.path + suffix, "w") as out:
            out.write(raw if isinstance(raw, str) else json.dumps(raw))

    def read(self, suffix=""):
        with open(self.path + suffix) as source:
            return source.read()

    def test_a_save_logs_each_change_with_who_then_tells_the_save_done_point(self):
        api.save_config(self.kit, dict(self.old, check_interval=0), by="dashboard: interval")
        self.assertEqual(json.loads(self.read())["check_interval"], 0)
        self.assertEqual(self.kit.lines, ["config changed: check_interval: 60 → 0 (dashboard: interval)"])
        self.assertEqual([(config["check_interval"], config["title"], changed) for config, changed in self.done],
                         [(0, "PR watch", [("check_interval", 60, 0)])],
                         "the config as it reads after the save, filled in, and each change with its two values")
        api.save_config(self.kit, dict(self.old, check_interval=0))
        self.assertEqual((len(self.kit.lines), len(self.done)), (1, 1), "the same again: no line, nothing told")

    def test_who_saved_is_the_caller_else_pr_watch_by_else_the_script(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_BY": "pr-watch-ctl.sh"}):
            api.save_config(self.kit, dict(self.old, check_interval=300))
        self.assertEqual(self.kit.lines, ["config changed: check_interval: 60 → 300 (pr-watch-ctl.sh)"])

    def test_each_feature_compares_its_keys_as_its_parts_read_them_in_turn(self):
        self.kit.on("save.compare", lambda config: dict(config, title=config["title"].lower()))
        self.kit.on("save.compare", lambda config: dict(config, title=config["title"].strip()))
        self.assertEqual(api.config_changes(self.kit, dict(self.old, title="PR watch"),
                                            dict(self.old, title=" pr WATCH ")), [],
                         "each hook gets the answer of the one before")
        self.assertEqual(api.config_changes(self.kit, self.old, dict(self.old, title="Other")), ["title"])
        api.save_config(self.kit, dict(self.old, title=" pr WATCH "))
        self.assertEqual((self.kit.lines, self.done), ([], []), "no change as the features read it: no line")

    def test_a_compare_that_fails_keeps_the_save_with_no_line(self):
        self.kit.on("save.compare", lambda config: config["no such key"])
        api.save_config(self.kit, dict(self.old, check_interval=300))
        self.assertEqual(json.loads(self.read())["check_interval"], 300, "the save counts")
        self.assertEqual((self.kit.lines, self.done), ([], []), "the list of changes does not: nothing to tell")

    def test_with_backup_the_last_good_one_is_kept_and_one_that_does_not_read_apart(self):
        api.save_config(self.kit, dict(self.old, check_interval=300), backup=True)
        self.assertEqual(json.loads(self.read(".bak"))["check_interval"], 60)
        self.write("{ a typo")
        api.save_config(self.kit, dict(self.old, check_interval=120), backup=True)
        self.assertEqual((self.read(".broken"), json.loads(self.read(".bak"))["check_interval"]), ("{ a typo", 60),
                         "Undo last save never puts back a file that does not read")
        self.assertEqual(len(self.done), 1, "no change is known from a file that did not read")

    def test_an_update_moves_old_switches_once_and_logs_it(self):
        self.write(dict(self.old, notifications=False, auto_approve=True, auto_review={"enabled": False}))
        self.assertIn("would move", api.move_switches(self.kit, dry=True))
        self.assertEqual(json.loads(self.read())["notifications"], False, "a dry run writes nothing")
        self.assertEqual(api.move_switches(self.kit), "switches moved to {\"on\": …}")
        moved = json.loads(self.read())
        self.assertEqual((moved["notifications"], moved["auto_approve"], moved["auto_review"]),
                         ({"on": False}, {"on": True}, {"on": False}))
        self.assertEqual(len(self.kit.lines), 1)
        self.assertRegex(self.kit.lines[0], r"^config moved: notifications.*auto_review\.enabled.*\(update\)$")
        self.assertEqual(self.done, [], "the switches read the same: nothing for the save.done point")
        stamp = os.stat(self.path).st_mtime_ns
        self.assertIsNone(api.move_switches(self.kit))
        self.assertEqual((len(self.kit.lines), os.stat(self.path).st_mtime_ns), (1, stamp), "once")


if __name__ == "__main__":
    unittest.main()
