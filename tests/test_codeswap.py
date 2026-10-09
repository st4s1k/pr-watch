"""A watcher check that meets new code under it ends quietly (bin/codeswap.py): the code on disk is told by
the updates feature's running() (the app's VERSION, a checkout's HEAD), here given. No process started."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import codeswap  # noqa: E402
from updates import api as updates  # noqa: E402


class Swapped(unittest.TestCase):

    def setUp(self):
        started = mock.patch.object(codeswap, "STARTED", "v1.0.0")
        started.start()
        self.addCleanup(started.stop)
        self.logged = []

    def on_disk(self, version):
        running = mock.patch.object(updates, "running", side_effect=version if callable(version) else lambda: version)
        running.start()
        self.addCleanup(running.stop)

    def step_fails(self):
        """A step's failure handler, as the watcher's: end_if_swapped() first, then its record (here raised)."""
        try:
            raise ModuleNotFoundError("No module named 'channeljoin'")
        except ModuleNotFoundError:
            codeswap.end_if_swapped()
            raise

    def test_on_the_code_it_started_on_a_failure_is_reported(self):
        self.on_disk("v1.0.0")
        with self.assertRaises(ModuleNotFoundError):
            codeswap.run(self.step_fails, self.logged.append)
        self.assertEqual(self.logged, [])

    def test_on_new_code_the_run_ends_with_one_line(self):
        self.on_disk("v1.1.0")
        codeswap.run(self.step_fails, self.logged.append)
        self.assertEqual(self.logged, ["watcher run ended early: the code was updated under it (v1.0.0 -> v1.1.0); "
                                       "the next one runs on the new code"])

    def test_a_failure_outside_a_steps_handler_ends_quietly_too(self):
        """A step's own import of a module the release removed, before its try."""
        self.on_disk("v1.1.0")
        codeswap.run(lambda: __import__("channeljoin"), self.logged.append)
        self.assertEqual(len(self.logged), 1)

    def test_code_that_cannot_be_told_is_no_swap(self):
        def broken():
            raise RuntimeError("git rev-parse: not a git repository")
        self.on_disk(broken)
        with self.assertRaises(ModuleNotFoundError):
            codeswap.run(self.step_fails, self.logged.append)
        self.assertEqual(self.logged, [])


class Turns(unittest.TestCase):
    """The review timer's turns: on new code it starts again on it, in its place, before its next turn runs."""

    def setUp(self):
        started = mock.patch.object(codeswap, "STARTED", "v1.0.0")
        started.start()
        self.addCleanup(started.stop)
        self.on_disk, self.started_again = "v1.0.0", []

    def turns(self):
        running = mock.patch.object(updates, "running", side_effect=lambda: self.on_disk)
        running.start()
        self.addCleanup(running.stop)
        return codeswap.turns(0, execv=lambda path, args: self.started_again.append((path, args)))

    def test_on_the_code_it_started_on_each_turn_comes(self):
        turns = self.turns()
        next(turns)
        next(turns)
        self.assertEqual(self.started_again, [])

    def test_on_new_code_it_starts_again_on_it_before_the_turn(self):
        turns = self.turns()
        next(turns)
        self.on_disk = "v1.1.0"
        next(turns)                                        # a real exec never comes back
        self.assertEqual(self.started_again, [(sys.executable, [sys.executable] + sys.argv)])


if __name__ == "__main__":
    unittest.main()
