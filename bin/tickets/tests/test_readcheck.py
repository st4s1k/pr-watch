"""My tickets' read of Jira at each check (read.py, bin/ticketread.py): in a process of its own the check never waits
for, one at a time, taken over when its process died; two checks a few seconds apart read once; the tab opened reads
when the kept read is older than one check. On the test kit with its fake Jira (test_read.Reading). Seconds."""
import os
import subprocess
import sys
import threading
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, jira  # noqa: E402
from tickets import fields, read, search  # noqa: E402
from tickets.tests.test_read import Reading, issue, mine, pages  # noqa: E402

READ = (jira.ME, search.SEARCH)                      # a read asks who you are, then your tickets
LAUNCH = read.launch                                   # the real one: each test's kit swaps it


class AtCheck(Reading, unittest.TestCase):

    def test_a_check_reads_when_the_last_read_is_61_s_old_two_checks_5_s_apart_once_and_the_fields_once_a_day(self):
        kit = self.kit([issue("API-1")])
        self.check(kit)
        kit.clock.move(seconds=5)
        self.check(kit)
        self.assertEqual(self.paths(), [fields.FIELDS, *READ], "Check now 5 s after the check: one read")
        kit.clock.move(seconds=56)
        self.check(kit)
        self.assertEqual(self.paths(), [fields.FIELDS, *READ, *READ], "61 s: again, the ids kept")
        self.assertNotIn("reading", read.kept(kit.state_dir), "the read ended")
        kit.clock.move(hours=24)
        self.check(kit)
        self.assertEqual(self.paths()[-3:], [fields.FIELDS, *READ], "a day: the ids asked again")

    def test_a_check_with_a_jira_that_answers_after_10_s_ends_at_once_and_the_read_lands_later(self):
        kit = self.kit()
        answered, reads = threading.Event(), []

        def slow(body):                                   # Jira's answer, 10 s later on the kit's clock
            answered.wait(5)
            return pages([issue("API-1")])(body) if mine(body) else {"issues": [], "isLast": True}
        self.jira.answers[search.SEARCH] = slow
        self.launch(lambda state_dir, at: reads.append(threading.Thread(
            target=read.run, args=(kit, kit.config(), state_dir, at), daemon=True)) or reads[-1].start())
        started = time.monotonic()
        kept = self.check(kit)
        self.assertLess(time.monotonic() - started, 2, "the check does not wait for Jira")
        self.assertEqual((kept.get("rows"), kept["reading"]), (None, kit.clock.stamp()), "the read runs")
        claimed = kit.clock.stamp()
        kit.clock.move(seconds=10)
        answered.set()
        reads[0].join(5)
        kept = read.kept(kit.state_dir)
        self.assertEqual(([row["key"] for row in kept["rows"]], kept["at"], "reading" in kept),
                         (["API-1"], claimed, False))

    def test_a_read_still_running_when_the_next_check_comes_is_not_started_twice(self):
        kit = self.kit([issue("API-1")])
        self.launch(lambda state_dir, at: None)          # its process runs on, say Jira is slow
        self.check(kit)
        first = kit.clock.stamp()
        kit.clock.move(seconds=61)
        self.check(kit)
        self.assertEqual(self.launched, [first], "it still runs: left alone")
        kit.clock.move(seconds=read.STALE - 61)
        self.check(kit)
        self.assertEqual(self.launched, [first, kit.clock.stamp()], "2 min on, its process died: taken over")

    def test_a_read_taken_over_reads_nothing_and_its_process_runs_detached(self):
        kit = self.kit([issue("API-1")])
        self.launch(lambda state_dir, at: None)
        self.check(kit)
        files.write_json(read.path(kit.state_dir), dict(read.kept(kit.state_dir), reading="2026-10-06T10:02:00Z"))
        self.assertEqual(read.run(kit, kit.config(), kit.state_dir, kit.clock.stamp()).get("rows"), None)
        self.assertEqual(self.jira.calls, [], "another read holds it now")
        with mock.patch.object(subprocess, "Popen") as popen:
            LAUNCH(kit.state_dir, kit.clock.stamp())
        command, options = popen.call_args
        self.assertEqual(command[0][-4:], [read.SCRIPT, "read", kit.state_dir, kit.clock.stamp()])
        self.assertTrue(os.path.isfile(read.SCRIPT))
        self.assertTrue(options["start_new_session"], "it outlives the watcher's process")

    def test_no_process_to_launch_is_a_failed_read_that_keeps_the_rows(self):
        kit = self.kit([issue("API-1")])
        before = self.check(kit)

        def refused(state_dir, at):
            raise OSError("Resource temporarily unavailable")
        self.launch(refused)
        kit.clock.move(minutes=1)
        kept = self.check(kit)
        self.assertEqual((kept["rows"], kept["failedAt"], "reading" in kept),
                         (before["rows"], kit.clock.stamp(), False))
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "report"], [("Jira", "error")])

    def test_the_tab_opened_reads_when_the_kept_read_is_older_than_one_check(self):
        kit = self.kit([issue("API-1")])
        kit.settings_now["check_interval"] = 300
        self.check(kit)
        kit.clock.move(minutes=4)
        read.opened(kit, kit.config(), kit.state_dir)
        self.assertEqual(self.paths().count(search.SEARCH), 1, "the check read it 4 min ago")
        kit.clock.move(minutes=1)
        read.opened(kit, kit.config(), kit.state_dir)
        self.assertEqual(self.paths().count(search.SEARCH), 2)


if __name__ == "__main__":
    unittest.main()
