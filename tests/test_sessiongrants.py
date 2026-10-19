"""What PR Watch's own sessions hold under the running release, written at each check into each one's file of what it
is given after its launch (bin/sessiongrants.py), read by its guard at each call. Bug (2026-10-16, v1.174.12): a fix
session started before v1.174.10 was refused `change-done`. Temporary state folders; nothing is launched. Seconds."""
import json
import os
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from guard import api as guard  # noqa: E402
from tickets import read, starts  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import fixtools  # noqa: E402
import sessiongrants  # noqa: E402


class Writes(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.config = {"state_dir": self.folder.name, "repos": []}

    def start(self, ticket, **record):
        files.write_json(devstart.path(self.config), {**files.read_json(devstart.path(self.config)), ticket: record})

    def test_auto_fix_s_running_session_gets_this_release_s_words(self):
        self.start("api#ABC-1", state="started", session="s1")
        self.start("api#ABC-2", state="ended", session="s2")
        self.start("api#ABC-3", state="started")
        given = devhands.grants_path(self.config, "s1")
        files.write_json(given, {"api#200": {"folder": "/w/api-200", "branch": "feature/ABC-1"}})
        sessiongrants.write(self.config)
        kept = files.read_json(given)
        self.assertEqual(kept[guard.NOW], {"ctl_words": list(fixtools.CTL_WORDS)})
        self.assertEqual(kept["api#200"], {"folder": "/w/api-200", "branch": "feature/ABC-1"},
                         "what it was given stays")
        self.assertFalse(os.path.exists(devhands.grants_path(self.config, "s2")), "an ended session gets nothing")
        limits = guard.limits(["/w/api-199"], ctl_words=("ack",), more=given)
        self.assertIn("change-done", guard.grown(limits)["ctl_words"])

    def test_the_session_on_a_ticket_gets_its_family_s_keys(self):
        """Bug (2026-10-16, v1.174.6): a story's session started under v1.174.5 was refused a comment on its own
        subtask: its launch had no Jira keys. The keys: its ticket, its story, the subtasks its start kept and the ones
        the kept read has now."""
        files.write_json(starts.path(self.folder.name), {
            "ABC-1": {"key": "ABC-1", "state": "started", "session": "t1", "subtasks": ["ABC-11"]},
            "ABC-2": {"key": "ABC-21", "state": "started", "session": "t2"},
            "ABC-3": {"key": "ABC-3", "state": "ended", "session": "t3"}})
        subtask = {"subtask": True, "parent": {"key": "ABC-1"}}
        files.write_json(read.path(self.folder.name), {"rows": [{"key": "ABC-12", **subtask}],
                                                       "family": [{"key": "ABC-13", **subtask}]})
        sessiongrants.write(self.config)
        now = files.read_json(devhands.grants_path(self.config, "t1"))[guard.NOW]
        words = list(fixtools.CTL_WORDS)
        self.assertEqual(now, {"jira_keys": ["ABC-1", "ABC-11", "ABC-13", "ABC-12"], "ctl_words": words},
                         "it fixes its PR too: it marks a handed change done (bug 2026-10-19, API-4814, v1.182.0)")
        self.assertEqual(files.read_json(devhands.grants_path(self.config, "t2"))[guard.NOW],
                         {"jira_keys": ["ABC-21", "ABC-2"], "ctl_words": words}, "a subtask's session: its ticket and its story")
        self.assertFalse(os.path.exists(devhands.grants_path(self.config, "t3")), "an ended session gets nothing")

    def test_it_writes_only_what_changed(self):
        self.start("api#ABC-1", state="started", session="s1")
        sessiongrants.write(self.config)
        given = devhands.grants_path(self.config, "s1")
        os.utime(given, (1, 1))
        sessiongrants.write(self.config)
        self.assertEqual(os.stat(given).st_mtime, 1, "the same words: the file is not written again")

    def test_it_runs_after_each_check(self):
        hooked = []
        sessiongrants.register(type("Host", (), {"on": lambda self, point, hook: hooked.append((point, hook))})())
        self.start("api#ABC-1", state="started", session="s1")
        [(point, hook)] = hooked
        hook({"repos": []}, self.folder.name, "2026-10-16T10:00:00Z")
        self.assertEqual(point, "check")
        self.assertIn(guard.NOW, json.load(open(devhands.grants_path(self.config, "s1"))))


if __name__ == "__main__":
    unittest.main()
