"""tests/cleanup.py: what a test makes ends with it, also when it fails or its wait runs out: a loop it started in
the background is ended, its temp folder deleted. Item: six runner loops from test_testsjob's world ran on for hours
after their test run.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import time
import unittest

import cleanup


def gone(pid):
    """<pid> ended, within 5 s (a killed child of a shell that has ended is reaped by launchd)."""
    for _ in range(50):
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return True
        time.sleep(0.1)
    return False


class Ends(unittest.TestCase):
    def test_a_failed_test_ends_the_loop_it_started_and_deletes_its_temp_folder(self):
        class Inner(unittest.TestCase):
            def test_starts_a_loop_and_fails(self):
                self.folder = cleanup.temp_folder(self)
                r = cleanup.run(self, ["/bin/bash", "-c", "sleep 60 >/dev/null 2>&1 & echo $!"])   # a loop, left going
                self.loop = int(r.stdout)
                self.fail("on purpose")
        inner = Inner("test_starts_a_loop_and_fails")
        result = unittest.TestResult()
        inner.run(result)
        self.assertEqual(len(result.failures), 1)
        self.assertTrue(gone(inner.loop), "the loop outlived its test")
        self.assertFalse(os.path.exists(inner.folder))

    def test_a_run_past_its_wait_is_ended_at_once_with_what_it_started(self):
        pids = os.path.join(cleanup.temp_folder(self), "pids")
        began = time.time()
        with self.assertRaises(subprocess.TimeoutExpired):
            cleanup.run(self, ["/bin/bash", "-c", f'sleep 60 & echo $! > "{pids}"; wait'], timeout=1)
        self.assertLess(time.time() - began, 10)
        with open(pids) as f:
            self.assertTrue(gone(int(f.read())), "the run's child outlived its wait")

    def test_input_and_output_are_as_subprocess_run_gives_them(self):
        r = cleanup.run(self, ["/bin/cat"], input="hello\n")
        self.assertEqual((r.returncode, r.stdout, r.stderr), (0, "hello\n", ""))


if __name__ == "__main__":
    unittest.main()
