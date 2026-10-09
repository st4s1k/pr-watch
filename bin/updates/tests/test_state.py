"""What the updates remember (state.py): update.json, a broken one kept aside and said through the host's Errors
panel, when the next full look is due, and an update's line in actions.log. On the test kit, its clock fixed
(PR_WATCH_NOW). Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import state  # noqa: E402

NOW = "2030-01-01T12:00:00Z"


class State(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = dict(self.kit.config(), update_check_interval=21600)
        patch = mock.patch.dict(os.environ, {"PR_WATCH_NOW": NOW})
        patch.start()
        self.addCleanup(patch.stop)

    def test_a_broken_update_json_is_kept_aside_and_said_through_the_host(self):
        with open(state.path(self.config), "w") as out:
            out.write("{not json")
        self.assertEqual(state.read_state(self.kit, self.config), {}, "a look starts again")
        [(kind, args, fields)] = self.kit.reported
        self.assertEqual((kind, args[:3]),
                         ("report", ("state", "warning", "update.json was broken and was started again")))
        self.assertTrue(os.path.exists(state.path(self.config) + ".broken"), "kept for a bug report")
        state.remember(self.kit, self.config, notified="v1.1.0")
        state.remember(self.kit, self.config, autoTried="v1.1.0")
        self.assertEqual(state.read_state(self.kit, self.config), {"notified": "v1.1.0", "autoTried": "v1.1.0"})

    def test_the_full_look_is_due_by_its_interval_and_a_failed_one_after_30_min(self):
        self.assertTrue(state.due(self.kit, self.config), "no look yet")
        state.remember(self.kit, self.config, checkedAt="2030-01-01T10:00:00Z")
        self.assertFalse(state.due(self.kit, self.config), "2 h of 6")
        state.remember(self.kit, self.config, error="fetch failed")
        self.assertTrue(state.due(self.kit, self.config), "failed: again after 30 min at most")
        self.assertFalse(state.due(self.kit, dict(self.config, update_check_interval=0)), "Off: never")
        state.remember(self.kit, self.config, checkedAt="not a time")
        with self.assertRaises(ValueError):
            state.due(self.kit, self.config)               # the watcher's step says it in the Errors panel

    def test_an_update_s_line_in_actions_log(self):
        state.log_action(self.config, "updated v1.0.0 -> v1.1.0\n  (app): steps")
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            line = source.read()
        self.assertRegex(line, r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ pr-watch updated v1\.0\.0 -> v1\.1\.0 \(app\): "
                               r"steps\n$")


if __name__ == "__main__":
    unittest.main()
