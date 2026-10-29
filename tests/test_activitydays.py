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
