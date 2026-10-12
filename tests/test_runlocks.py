"""The lock files that say what runs (bin/core/runlocks.py, on core/files.py's held() and taken()): a watcher check's
and an update's. One holder at a time; an update's swap waits for the running check, and gives up on one that runs
on. No sandbox: a temporary state folder, the other holder a thread."""
import os
import shutil
import sys
import tempfile
import threading
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import runlocks  # noqa: E402


class Held(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def check_runs(self):
        """A check in a thread that holds the check's lock until the returned event is set."""
        holding, end = threading.Event(), threading.Event()

        def check():
            with runlocks.held(self.state, runlocks.CHECK):
                holding.set()
                end.wait(60)
        thread = threading.Thread(target=check)
        thread.start()
        self.addCleanup(thread.join)
        self.addCleanup(end.set)
        self.assertTrue(holding.wait(30), "the check holds its lock")
        return end

    def test_one_holder_at_a_time_and_taken_says_so(self):
        self.assertFalse(runlocks.taken(self.state, runlocks.CHECK), "nothing runs")
        with runlocks.held(self.state, runlocks.CHECK) as mine:
            self.assertTrue(mine)
            self.assertTrue(runlocks.taken(self.state, runlocks.CHECK), "a check runs")
            self.assertFalse(runlocks.taken(self.state, runlocks.UPDATE), "an update's lock is its own")
            with runlocks.held(self.state, runlocks.CHECK) as second:
                self.assertFalse(second, "no second check meanwhile")
        self.assertFalse(runlocks.taken(self.state, runlocks.CHECK), "let go at the block's end")
        self.assertFalse(runlocks.taken(os.path.join(self.state, "none"), runlocks.CHECK), "no state folder")

    def test_ours_says_this_process_holds_it_until_its_block_ends(self):
        self.assertFalse(runlocks.ours(runlocks.CHECK))
        with runlocks.held(self.state, runlocks.CHECK):
            self.assertTrue(runlocks.ours(runlocks.CHECK), "the check runs here")
            self.assertFalse(runlocks.ours(runlocks.UPDATE))
            with runlocks.held(self.state, runlocks.CHECK) as second:
                self.assertFalse(second)
            self.assertTrue(runlocks.ours(runlocks.CHECK), "a second try that failed lets go of nothing")
        self.assertFalse(runlocks.ours(runlocks.CHECK), "let go at the block's end")

    def test_a_wait_takes_the_lock_once_the_check_ends(self):
        end = self.check_runs()
        threading.Timer(0.5, end.set).start()              # the check ends half a second later
        with runlocks.held(self.state, runlocks.CHECK, wait=30) as mine:
            self.assertTrue(mine)
            self.assertTrue(end.is_set(), "only once the check ended")

    def test_a_wait_gives_up_on_a_check_that_runs_on(self):
        self.check_runs()
        with runlocks.held(self.state, runlocks.CHECK, wait=0.5) as mine:
            self.assertFalse(mine)
        self.assertTrue(runlocks.taken(self.state, runlocks.CHECK), "the check still holds it")


if __name__ == "__main__":
    unittest.main()
