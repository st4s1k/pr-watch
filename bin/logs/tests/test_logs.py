"""The logs plugin alone: each log of the state folder moves to archive/<name>-<day>.log.gz once a day, the archives
older than keep_logs_days go, errors.log stays, and a line written during the move is kept once. A temporary state
folder, the date given. Seconds."""
import gzip
import os
import shutil
import sys
import tempfile
import unittest
from datetime import date, timedelta
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, log  # noqa: E402
from kit import Kit  # noqa: E402
from logs import api, rotate  # noqa: E402

TODAY = date(2026, 10, 29)


def gz(day, name="actions"):
    return f"{name}-{day.isoformat()}.log.gz"


class Logs(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.archive = os.path.join(self.state, api.ARCHIVE)

    def read(self, *path):
        with open(os.path.join(self.state, *path)) as source:
            return source.read()

    def archived(self, name):
        with gzip.open(os.path.join(self.archive, name), "rt") as source:
            return source.read()

    def old_archive(self, days_ago, name="actions"):
        os.makedirs(self.archive, exist_ok=True)
        path = os.path.join(self.archive, gz(TODAY - timedelta(days=days_ago), name))
        with gzip.open(path, "wt") as out:
            out.write("old\n")
        return path

    def test_yesterdays_log_moves_to_archive(self):
        log.log_action(self.state, "first")
        api.due(self.state, TODAY, 7)
        self.assertIn(" first\n", self.archived(gz(TODAY - timedelta(days=1))))
        self.assertFalse(os.path.exists(os.path.join(self.state, "actions.log")))
        log.log_action(self.state, "second")
        self.assertEqual([line.split(" ", 1)[1] for line in self.read("actions.log").splitlines()], ["second"])

    def test_a_line_written_during_the_move_is_kept_once(self):
        log.log_action(self.state, "before")
        compress = rotate.compress

        def late(part, target):
            log.log_action(self.state, "during")
            compress(part, target)

        with mock.patch.object(rotate, "compress", late):
            api.due(self.state, TODAY, 7)
        old = self.archived(gz(TODAY - timedelta(days=1)))
        self.assertEqual((old.count("before"), old.count("during")), (1, 0))
        self.assertEqual((self.read("actions.log").count("during"), self.read("actions.log").count("before")), (1, 0))

    def test_once_a_day(self):
        log.log_action(self.state, "one")
        api.due(self.state, TODAY, 7)
        log.log_action(self.state, "two")
        api.due(self.state, TODAY, 7)
        self.assertIn("two", self.read("actions.log"), "the same day moves nothing")
        api.due(self.state, TODAY + timedelta(days=1), 7)
        self.assertFalse(os.path.exists(os.path.join(self.state, "actions.log")))
        self.assertIn("two", self.archived(gz(TODAY)))

    def test_old_days_go_and_a_changed_setting_applies(self):
        eight, six = self.old_archive(8), self.old_archive(6)
        api.due(self.state, TODAY, 7)
        self.assertEqual((os.path.exists(eight), os.path.exists(six)), (False, True))
        api.due(self.state, TODAY + timedelta(days=1), 3)
        self.assertFalse(os.path.exists(six))

    def test_errors_log_stays(self):
        files.write_text(os.path.join(self.state, "errors.log"), "{}")
        log.log_action(self.state, "x")
        api.due(self.state, TODAY, 7)
        self.assertEqual(self.read("errors.log"), "{}")
        self.assertFalse(os.path.exists(os.path.join(self.archive, "errors-2026-10-28.log.gz")))

    def test_another_holds_the_lock(self):
        log.log_action(self.state, "x")
        os.makedirs(self.archive)
        with files.held(os.path.join(self.archive, ".rotate.lock")) as mine:
            self.assertTrue(mine)
            api.due(self.state, TODAY, 7)
        self.assertTrue(os.path.exists(os.path.join(self.state, "actions.log")))
        self.assertFalse(os.path.exists(os.path.join(self.archive, ".rotated")))

    def test_read_days_gives_the_archive_then_today(self):
        log.log_action(self.state, "late")
        api.due(self.state, TODAY, 7)
        log.log_action(self.state, "now")
        self.old_archive(9)
        lines = api.read_days(self.state, "actions.log", 7, TODAY)
        self.assertEqual([line.split(" ", 1)[1] for line in lines], ["late", "now"])

    def test_read_past_gives_only_the_archived_days(self):
        for ago, text in ((2, "two"), (1, "one")):
            os.makedirs(self.archive, exist_ok=True)
            with gzip.open(os.path.join(self.archive, gz(TODAY - timedelta(days=ago))), "wt") as out:
                out.write(f"{text}\n")
        self.old_archive(9)
        log.log_action(self.state, "now")
        self.assertEqual(api.read_past(self.state, "actions.log", 7, TODAY), ["two", "one"])

    def test_a_check_s_start_moves_the_day_before_its_lines(self):
        kit = Kit(config={"keep_logs_days": 7})
        self.addCleanup(kit.close)
        api.register(kit)
        log.log_action(kit.state_dir, "a line")
        kit.fire("check.start", kit.settings_now, kit.state_dir, kit.clock().strftime("%Y-%m-%dT%H:%M:%SZ"))
        yesterday = kit.clock().astimezone().date() - timedelta(days=1)
        self.assertIn("a line", self.archived_in(kit.state_dir, gz(yesterday)))
        log.log_action(kit.state_dir, "today's line")
        with open(os.path.join(kit.state_dir, "actions.log")) as today:
            self.assertIn("today's line", today.read())
        self.assertNotIn("today's line", self.archived_in(kit.state_dir, gz(yesterday)))

    @staticmethod
    def archived_in(state, name):
        with gzip.open(os.path.join(state, api.ARCHIVE, name), "rt") as source:
            return source.read()


if __name__ == "__main__":
    unittest.main()
