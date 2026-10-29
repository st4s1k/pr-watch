"""Undo last save shows what it changes (dashboard/configundo.py): the preview lists only the keys the undo changes,
each with its value now and the one it goes back to, the repos that come or go as one row, never phone_access; which
save it undoes and who made it (settings.log); nothing to undo says why; the rollback applies only while both files
are as the preview showed them. No sandbox: a temporary config.json (PR_WATCH_CONFIG) and state folder, GitHub not
asked (the preview checks the shape only; the rollback's apply is a stand-in here)."""
import gzip
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import configundo  # noqa: E402

SAVED = datetime(2026, 10, 7, 11, 2, 0, tzinfo=timezone.utc)   # the backup's time: the save it undoes


class Case(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="pr-watch-configundo-")
        self.addCleanup(shutil.rmtree, self.home, ignore_errors=True)
        self.state = os.path.join(self.home, "state")
        os.makedirs(self.state)
        self.path = os.path.join(self.state, "config.json")   # the state folder is the config's own (core/home.py)
        patch = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": self.path})
        patch.start()
        self.addCleanup(patch.stop)

    def config(self, **changed):
        base = {"me": "you", "state_dir": self.state, "tickets_dir": os.path.join(self.home, "tickets"),
                "check_interval": 60, "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/auth", "name": "auth"}]}
        return dict(base, **changed)

    def write(self, now, back=None, broken=False):
        with open(self.path, "w") as out:
            out.write('{"me": "you",' if broken else json.dumps(now))
        if back is not None:
            with open(self.path + ".bak", "w") as out:
                json.dump(back, out)
            os.utime(self.path + ".bak", (SAVED.timestamp(), SAVED.timestamp()))

    def logged(self, *lines):
        with open(os.path.join(self.state, "settings.log"), "a") as log:
            log.writelines(line + "\n" for line in lines)


class Preview(Case):
    def test_only_the_keys_that_change_with_now_and_back(self):
        back = self.config(check_interval=300, repos=[{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}],
                           phone_access=True)
        self.write(self.config(), back)
        said = configundo.preview(self.state)
        self.assertEqual(said["changes"], [{"key": "check_interval", "now": 60, "back": 300},
                                           {"key": "repos", "now": ["auth"], "back": ["web"]}],
                         "a default written out is no change; an undo never lets the phone in")
        self.assertEqual((said["at"], said["why"]), ("2026-10-07T11:02:00Z", None))
        self.assertTrue(said["mark"])

    def test_a_repo_s_own_switch_is_its_own_row(self):
        back = self.config(repos=[{"repo": "acme/api", "name": "api", "auto_review": False}, {"repo": "acme/auth", "name": "auth"}])
        self.write(self.config(), back)
        self.assertEqual(configundo.preview(self.state)["changes"], [{"key": "repos.api.auto_review", "now": True, "back": False}])

    def test_a_repo_s_own_setting_the_undo_takes_away_is_listed(self):
        now = self.config(repos=[{"repo": "acme/api", "name": "api", "review_level": "comments"}, {"repo": "acme/auth", "name": "auth"}])
        self.write(now, self.config())
        self.assertEqual(configundo.preview(self.state)["changes"], [{"key": "repos.api.review_level", "now": "comments", "back": None}])

    def test_a_repo_of_another_owner_by_the_same_name_says_whose(self):
        back = self.config(repos=[{"repo": "other/api", "name": "api"}, {"repo": "acme/auth", "name": "auth"}])
        self.write(self.config(), back)
        self.assertEqual(configundo.preview(self.state)["changes"], [{"key": "repos", "now": ["acme/api"], "back": ["other/api"]}])

    def test_a_backup_that_would_not_save_is_never_offered(self):
        self.write(self.config(), self.config(check_interval=5))
        said = configundo.preview(self.state)
        self.assertEqual(said["changes"], [])
        self.assertTrue(said["why"].startswith("The version before the last save no longer saves: check_interval: "), said["why"])

    def test_who_made_the_save_comes_from_settings_log(self):
        self.write(self.config(), self.config(check_interval=300))
        self.assertIsNone(configundo.preview(self.state)["by"], "settings.log does not say")
        self.logged("2026-10-07T09:00:00Z config changed: title: A → B (dashboard: Settings)",
                    "2026-10-07T11:02:01Z config changed: check_interval: 300 → 60 (phone: Settings)")
        self.assertEqual(configundo.preview(self.state)["by"], "Settings on the phone")
        self.logged("2026-10-07T11:02:02Z config changed: check_interval: 300 → 60 (dashboard: Settings)")
        self.assertEqual(configundo.preview(self.state)["by"], "Settings", "the last line of that save")

    def test_by_from_yesterdays_settings_log(self):
        self.write(self.config(), self.config(check_interval=300))
        os.makedirs(os.path.join(self.state, "archive"))
        with gzip.open(os.path.join(self.state, "archive", "settings-2026-10-07.log.gz"), "wt") as out:
            out.write("2026-10-07T11:02:01Z config changed: check_interval: 300 → 60 (phone: Settings)\n")
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-08T10:00:00Z"}):
            self.assertEqual(configundo.preview(self.state)["by"], "Settings on the phone")

    def test_nothing_to_undo_says_why(self):
        self.write(self.config())
        self.assertEqual(configundo.preview(self.state), {"changes": [], "why": "No earlier save to go back to."})
        self.write(self.config(), self.config(phone_access=True))
        said = configundo.preview(self.state)
        self.assertEqual((said["changes"], said["why"]), ([], "The last save changed nothing that is still different."))

    def test_a_config_json_that_does_not_read_is_the_current_side(self):
        self.write(None, self.config(), broken=True)
        said = configundo.preview(self.state)
        self.assertEqual(said["changes"], [])
        self.assertTrue(said["broken"].startswith("config.json does not parse"), said["broken"])


class Rollback(Case):
    def apply(self, raw, check_only, request=None, by=None):
        self.applied.append((raw, check_only, by))
        return {"ok": True, "errors": {}}

    def setUp(self):
        super().setUp()
        self.applied = []
        self.back = self.config(check_interval=300)
        self.write(self.config(), self.back)

    def test_the_mark_of_the_preview_applies_exactly_the_backup(self):
        mark = configundo.preview(self.state)["mark"]
        answer = configundo.rollback({"mark": mark}, self.apply)
        self.assertEqual((answer["ok"], answer["message"]), (True, "previous config restored"))
        self.assertEqual(self.applied, [(self.back, False, configundo.BY)])

    def test_a_backup_that_moved_since_the_preview_changes_nothing_too(self):
        mark = configundo.preview(self.state)["mark"]
        self.write(self.config(), self.config(check_interval=600))
        self.assertEqual((configundo.rollback({"mark": mark}, self.apply)["ok"], self.applied), (False, []))

    def test_a_config_json_that_moved_since_the_preview_changes_nothing(self):
        mark = configundo.preview(self.state)["mark"]
        self.write(self.config(check_interval=120))
        answer = configundo.rollback({"mark": mark}, self.apply)
        self.assertEqual((answer["ok"], self.applied), (False, []))
        self.assertIn("Open it again", answer["message"])

    def test_without_a_backup_nothing(self):
        os.remove(self.path + ".bak")
        self.assertEqual(configundo.rollback({}, self.apply), {"ok": False, "message": "no previous version to restore"})
        self.assertEqual(self.applied, [])


if __name__ == "__main__":
    unittest.main()
