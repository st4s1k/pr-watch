"""A session launched before the move to ~/.pr-watch keeps its folders and its grants (bug, 2026-10-24): its launch
limits name the old state folder; guard.grown() maps them to the new one and reads the grants file there. Temporary
folders; nothing is launched. Seconds."""
import json
import os
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import api as guard  # noqa: E402


class MovedState(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = os.path.realpath(self.tmp.name)
        self.old = os.path.join(root, "tickets", ".pr-watch")
        self.new = os.path.join(root, "home", ".pr-watch")
        os.makedirs(os.path.join(self.new, "devgrants"))
        self.more = os.path.join(self.old, "devgrants", "abc.json")     # gone: the state moved
        self.limits = guard.limits([os.path.join(self.old, "tickets", "K-1")], keys=["K-1"], more=self.more,
                                   ctl_words=["status"], jira_keys=["K-1"])
        patch = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": os.path.join(self.new, "config.json")})
        patch.start()
        self.addCleanup(patch.stop)

    def _grant(self, body):
        with open(os.path.join(self.new, "devgrants", "abc.json"), "w") as out:
            json.dump(body, out)

    def test_a_launched_folder_under_the_old_state_is_the_same_folder_under_the_new(self):
        self._grant({})
        grown = guard.grown(self.limits)
        self.assertIn(os.path.join(self.new, "tickets", "K-1"), grown["folders"])

    def test_the_grants_file_at_the_new_state_is_read(self):
        self._grant({"now": {"ctl_words": ["change-done"], "jira_keys": ["K-2"]},
                     "r#1": {"folder": "/w/one", "branch": "b1"}})
        grown = guard.grown(self.limits)
        self.assertIn("change-done", grown["ctl_words"])
        self.assertIn("K-2", grown["jira_keys"])
        self.assertIn("/w/one", grown["folders"])
        self.assertIn("b1", grown["branches"])

    def test_no_grants_file_anywhere_still_maps_the_folders(self):
        grown = guard.grown(self.limits)
        self.assertIn(os.path.join(self.new, "tickets", "K-1"), grown["folders"])

    def test_an_edit_under_the_new_state_passes_and_one_outside_is_refused(self):
        grown = guard.grown(self.limits)
        inside = {"tool_name": "Edit", "tool_input": {"file_path": os.path.join(self.new, "tickets", "K-1", "notes.md")}}
        outside = {"tool_name": "Edit", "tool_input": {"file_path": "/usr/local/outside.txt"}}
        self.assertEqual("", guard.check(inside, grown))
        self.assertNotEqual("", guard.check(outside, grown))


if __name__ == "__main__":
    unittest.main()
