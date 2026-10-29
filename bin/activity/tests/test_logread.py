"""logread.py alone: the Logs sheet's first load and Show older reach back into the archived days of events.log
(archive/events-<day>.log.gz), the lines there numbered below 0. A temporary state folder, the date given. Seconds."""
import gzip
import os
import shutil
import sys
import tempfile
import unittest
from datetime import date, timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from activity import logread  # noqa: E402

TODAY = date(2026, 10, 29)
YESTERDAY = (TODAY - timedelta(days=1)).isoformat()


def line(minute, text):
    return f"2026-10-28T10:{minute:02d}:00Z {text}"


class Logread(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        os.makedirs(os.path.join(self.state, "archive"))
        with gzip.open(os.path.join(self.state, "archive", f"events-{YESTERDAY}.log.gz"), "wt") as out:
            out.write(line(1, "api#1: new push") + "\n" + line(2, "api#2: new push") + "\n")
        with open(os.path.join(self.state, "events.log"), "w") as out:
            out.write(line(3, "api#3: new push") + "\n")

    def entries(self, **more):
        return logread.entries(self.state, {}, "events", days=7, today=TODAY, **more)

    def test_the_first_load_reaches_the_archived_days(self):
        found = self.entries()
        self.assertEqual([one["text"] for one in found["lines"]], ["api#1: new push", "api#2: new push", "api#3: new push"])
        self.assertEqual([one["n"] < 0 for one in found["lines"]], [True, True, False])
        self.assertFalse(found["older"])
        self.assertEqual(found["total"], 3)

    def test_a_day_without_a_file_yet_still_shows_the_archive(self):
        os.remove(os.path.join(self.state, "events.log"))
        found = self.entries()
        self.assertEqual([one["text"] for one in found["lines"]], ["api#1: new push", "api#2: new push"])
        self.assertEqual(self.entries(after=5)["lines"], [], "a follow reads only today's file")

    def test_show_older_steps_back_into_the_archive(self):
        first = self.entries(limit=1)
        self.assertEqual(([one["text"] for one in first["lines"]], first["older"]), (["api#3: new push"], True))
        second = self.entries(before=first["lines"][0]["n"], limit=1)
        self.assertEqual(([one["text"] for one in second["lines"]], second["older"]), (["api#2: new push"], True))
        third = self.entries(before=second["lines"][0]["n"], limit=1)
        self.assertEqual(([one["text"] for one in third["lines"]], third["older"]), (["api#1: new push"], False))

    def test_a_negative_before_is_answered_and_a_negative_after_refused(self):
        config = {"repos": [], "keep_logs_days": 7}
        status, found = logread.answer({"name": ["events"], "before": ["-1"]}, self.state, config)
        self.assertEqual((status, [one["text"] for one in found["lines"]]), (200, ["api#1: new push"]))
        self.assertEqual(logread.answer({"name": ["events"], "after": ["-1"]}, self.state, config)[0], 400)


if __name__ == "__main__":
    unittest.main()
