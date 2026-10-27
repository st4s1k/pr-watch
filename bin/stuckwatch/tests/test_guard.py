"""The stuck-check guard (bin/stuckwatch/guard.py): a check that never ends gets its stack saved, one line, one notice and
an end; a slow one that finishes inside the limit, or a paused one, is left alone. Seconds: no watcher, no GitHub."""
import os
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from stuckwatch import guard  # noqa: E402


class Stuck(unittest.TestCase):

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.now = 1000.0
        self.told, self.ended = [], []

    def guard(self, **fields):
        return guard.Guard(self.dir.name, self.told.append, limit=600, awake=lambda: self.now, die=self.ended.append,
                           **fields)

    def lines(self):
        with open(os.path.join(self.dir.name, "actions.log")) as log:
            return log.read().splitlines()

    def saved(self):
        return [name for name in os.listdir(self.dir.name) if name.startswith(guard.PREFIX)]

    def test_a_check_that_never_ends_is_restarted_and_its_stack_saved(self):
        child = subprocess.Popen(["sleep", "300"])
        self.addCleanup(child.wait)
        self.addCleanup(child.kill)
        watch = self.guard()
        self.now += 601
        seen = []
        looker = threading.Thread(target=lambda: seen.append(watch.tick()))   # as the guard's own thread does
        looker.start()
        looker.join()
        self.assertEqual(seen, [True])
        self.assertEqual(self.ended, [1])
        self.assertEqual(self.told, ["Watcher restarted: no check finished for 10 min; stuck in `sleep 300`"])
        self.assertEqual(len(self.lines()), 1)
        self.assertIn("Watcher restarted: no check finished for 10 min; stuck in `sleep 300`", self.lines()[0])
        [name] = self.saved()
        with open(os.path.join(self.dir.name, name)) as saved:
            text = saved.read()
        self.assertIn("sleep 300", text)
        self.assertIn("test_a_check_that_never_ends", text)          # the main thread's stack
        self.assertEqual(child.wait(timeout=10), -9)                 # its command was ended too

    def test_a_slow_check_that_finishes_inside_the_limit_is_left_alone(self):
        watch = self.guard()
        self.now += 599
        self.assertFalse(watch.tick())
        self.assertEqual((self.ended, self.told, self.saved()), ([], [], []))

    def test_a_pause_starts_the_count_again(self):
        watch = self.guard()
        self.now += 601
        with mock.patch.object(guard.netpause, "on", return_value=True):
            self.assertFalse(watch.tick())
        self.now += 300
        self.assertFalse(watch.tick())
        self.assertEqual(self.ended, [])

    def test_the_guard_thread_ends_a_check_that_hangs_and_stops_when_it_finishes(self):
        done = threading.Event()
        with guard.Guard(self.dir.name, self.told.append, limit=0.2, awake=time.monotonic, die=lambda code: done.set(),
                         poll=0.05):
            self.assertTrue(done.wait(5))
        finished = []
        with guard.Guard(self.dir.name, self.told.append, limit=0.3, awake=time.monotonic, die=finished.append,
                         poll=0.05):
            time.sleep(0.1)                                          # a check that ends inside the limit
        time.sleep(0.5)
        self.assertEqual(finished, [])


class Children(unittest.TestCase):

    def test_only_what_the_process_started_is_listed(self):
        table = "10 1 05:00 launchd\n20 10 04:00 python watcher\n21 20 03:00 gh api repos\n22 21 00:09:59 git fetch\n30 1 01:00 other"
        self.assertEqual([row[0] for row in guard.children(table, 20)], [21, 22])


if __name__ == "__main__":
    unittest.main()
