"""Activity (server.activity()) lists what actions.log and settings.log held on the days before today: their
archive/<name>-<day>.log.gz, back as many days as the logs are kept. A sandbox HOME and state folder. Seconds."""
import atexit
import gzip
import os
import shutil
import sys
import tempfile
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
sys.path.insert(0, TESTS)
HOME = tempfile.mkdtemp(prefix="pr-watch-activitydays-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
os.environ["PR_WATCH_NOW"] = "2026-10-28T22:00:00Z"

import prwatch  # noqa: E402
import server  # noqa: E402


class ActivityDays(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(dir=HOME)
        config = {"repos": [], "title": "PR Watch", "state_dir": self.state, "keep_logs_days": 7}
        for patch in (mock.patch.object(server, "settings_now", return_value=config),
                      mock.patch.object(server, "WATCH_DIR", self.state),
                      mock.patch.object(server, "review_passes", return_value=[])):
            patch.start()
            self.addCleanup(patch.stop)

    def test_check_now_reads_a_log_moved_during_the_check(self):
        events = os.path.join(self.state, "events.log")
        with open(events, "w") as out:
            out.write("2026-10-28T21:00:00Z api PR 1 (2 lines): new PR by ann: a\n"
                      "2026-10-28T21:01:00Z api PR 2 (2 lines): new PR by bob: b\n")
        sizes = server.log_sizes()
        os.makedirs(os.path.join(self.state, "archive"))
        os.rename(events, os.path.join(self.state, "archive", "events-moved.log"))
        line = "2026-10-28T22:00:00Z api PR 215 (2 lines): new PR by lena: x"
        with open(events, "w") as out:
            out.write(line + "\n")
        self.assertEqual(server.new_lines(sizes), [(line.partition(" ")[2], "event")])

    def test_activity_lists_yesterdays_archived_actions(self):
        yesterday = prwatch.clock().astimezone().date() - timedelta(days=1)
        os.makedirs(os.path.join(self.state, "archive"))
        with gzip.open(os.path.join(self.state, "archive", f"actions-{yesterday.isoformat()}.log.gz"), "wt") as out:
            out.write("2026-10-27T09:00:00Z pr-watch updated 1.0 -> 1.1\n")
        with open(os.path.join(self.state, "actions.log"), "w") as out:
            out.write("2026-10-28T09:00:00Z pr-watch updated 1.1 -> 1.2\n")
        found = server.activity()
        self.assertEqual([item["text"] for item in found["items"]], ["Updated 1.1 → 1.2", "Updated 1.0 → 1.1"])


if __name__ == "__main__":
    unittest.main()
