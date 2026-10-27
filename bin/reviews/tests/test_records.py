"""The review sessions' state folder and what its records say (bin/reviews/records.py): a session's tmux name, a PR's
latest pass (past.json), the Claude Code session in a window (sessions.json, else reopened.json), the folders
reopened sessions work in, and a state file that does not read. On the test kit: its state folder. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from reviews import api  # noqa: E402
from kit import Kit  # noqa: E402


class Records(unittest.TestCase):

    def setUp(self):
        kit = Kit()
        self.addCleanup(kit.close)
        self.config = kit.config()

    def keep(self, name, data):
        files.write_json(api.home(self.config, name), data)

    def test_the_state_folder_and_the_names_of_a_pr_s_sessions(self):
        self.assertEqual(api.home(self.config, "review-api-7", "status"),
                         os.path.join(self.config["state_dir"], "background", "review-api-7", "status"))
        self.assertEqual((api.session_name("api", "12"), api.reopened_name("api", 12)),
                         ("review-api-12", "review-api-12-2"))

    def test_an_old_window_is_found_until_it_ends(self):
        old, new = {"review-api-12": {}}, {"review-api-12": {}}
        self.assertEqual(api.name_in(old, "api", 12), "review-api-12")
        self.assertEqual(api.name_in({**old, **new}, "api", 12), "review-api-12", "both: the new one")
        self.assertEqual(api.name_in({}, "api", 12), "review-api-12", "none: the new one")
        gone = {"review-api-12-2": {}}
        self.assertEqual(api.name_in(gone, "api", 12, reopened=True), "review-api-12-2")
        self.assertEqual(api.name_in({**gone, "review-api-12-2": {}}, "api", 12, reopened=True), "review-api-12-2")
        self.assertEqual(api.name_in({}, "api", 12, reopened=True), "review-api-12-2")

    def test_a_file_is_read_as_the_kind_it_should_be_else_the_default(self):
        self.assertEqual(api.load(api.home(self.config, "queue.json"), []), [], "none")
        self.keep("queue.json", {"not": "a list"})
        self.assertEqual(api.load(api.home(self.config, "queue.json"), []), [], "another kind")
        self.keep("queue.json", [{"repo": "api", "pr": 7}])
        self.assertEqual(api.load(api.home(self.config, "queue.json"), []), [{"repo": "api", "pr": 7}])
        with open(api.home(self.config, "sessions.json"), "w") as out:
            out.write("{half")
        self.assertEqual(api.load(api.home(self.config, "sessions.json"), {}), {}, "one that does not read")

    def test_a_pr_s_latest_pass_is_the_last_past_json_keeps(self):
        self.assertIsNone(api.latest(self.config, "api", 7))
        self.keep("past.json", {"api#7": [{"session": "s-1"}, {"session": "s-2"}], "api#8": ["not a record"]})
        self.assertEqual(api.latest(self.config, "api", "7"), {"session": "s-2"})
        self.assertIsNone(api.latest(self.config, "api", 8))

    def test_the_session_in_a_window_and_the_folders_reopened_sessions_hold(self):
        self.keep("sessions.json", {"review-api-7": {"session": "s-7"}, "review-api-8": {}})
        self.keep("reopened.json", {"review-api-8-2": {"session": "s-8", "copy": "/c/api-8"},
                                    "review-api-9-2.next": {"pending": True, "copy": "/c/api-9"},
                                    "review-api-6-2": {"session": "s-6"}})
        self.assertEqual([api.session_at(self.config, name) for name in ("review-api-7", "review-api-8-2",
                                                                         "review-api-8", "review-api-5")],
                         ["s-7", "s-8", None, None])
        self.assertEqual(api.held_copies(self.config), {"/c/api-8", "/c/api-9"}, "one being reopened too")


if __name__ == "__main__":
    unittest.main()
