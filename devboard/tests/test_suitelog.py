"""board/suitelog.py: a release's suite log for the dev board's pane: each failed test with the last frame of its
traceback and the error's first lines, each failed check, from the rerun when it ran tests and failed, else the full
run; then the whole log, its first lines left out past a limit. Made-up logs in a temp folder.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "board"))
import suitelog as L  # noqa: E402

FAILED = """== tests
test_a (tests.test_x.A) ... FAIL

======================================================================
FAIL: test_a (tests.test_x.A)
A docstring line.
----------------------------------------------------------------------
Traceback (most recent call last):
  File "tests/test_x.py", line 10, in test_a
    self.helper()
  File "tests/test_x.py", line 20, in helper
    self.assertEqual(1, 2)
AssertionError: 1 != 2 : the two
differ here

======================================================================
ERROR: test_b (tests.test_x.B)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "tests/test_x.py", line 30, in test_b
    open("x")
FileNotFoundError: no x

----------------------------------------------------------------------
Ran 2 tests in 0.1s
== syntax
bin/y.py:3: invalid syntax
FAIL a file does not parse
SOME CHECKS FAILED (Ran 2 tests)
"""


def write(path, text):
    with open(path, "w") as f:
        f.write(text)


class SuiteLog(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.path = os.path.join(self.d, "suite-abc1234.log")
        write(self.path, FAILED)

    def tearDown(self):
        shutil.rmtree(self.d)

    def test_each_failure_its_last_frame_and_first_error_lines_and_each_failed_check(self):
        d = L.suite_log("v1.2.3", self.path)
        self.assertEqual(d["failed"], [
            {"name": "test_x.A.test_a", "lines": ['  File "tests/test_x.py", line 20, in helper', "    self.assertEqual(1, 2)",
                                                   "AssertionError: 1 != 2 : the two", "differ here"]},
            {"name": "test_x.B.test_b", "lines": ['  File "tests/test_x.py", line 30, in test_b', '    open("x")', "FileNotFoundError: no x"]},
            {"name": "check.syntax", "lines": ["a file does not parse", "bin/y.py:3"]}])
        self.assertEqual((d["log"][0], d["log"][-1], d["cut"], d["missing"]), ("== tests", "SOME CHECKS FAILED (Ran 2 tests)", 0, ""))

    def test_a_rerun_that_ran_tests_and_failed_names_what_still_fails_and_follows_the_full_log(self):
        write(self.path + ".rerun", "FAIL: test_a (tests.test_x.A)\n" + "-" * 70 + "\nTraceback (most recent call last):\n"
                                              '  File "t.py", line 1, in test_a\n    x()\nAssertionError: still\n' + "-" * 70
                                              + "\nRan 1 test in 0.1s\n\nFAILED (failures=1)\n")
        d = L.suite_log("v1.2.3", self.path)
        self.assertEqual([f["name"] for f in d["failed"]], ["test_x.A.test_a"])
        self.assertIn("── the rerun of the failed tests alone", d["log"][FAILED.count("\n") + 1])

    def test_a_rerun_that_ran_nothing_leaves_the_full_runs_failures(self):
        write(self.path + ".rerun", "the tests could not be listed\nRan 0 tests in 0.000s\n\nFAILED (errors=1)\n")
        self.assertEqual(len(L.suite_log("v1.2.3", self.path)["failed"]), 3)

    def test_a_long_log_keeps_its_end_and_counts_what_was_left_out(self):
        write(self.path, "".join(f"line {i}\n" for i in range(L.LINES + 25)))
        d = L.suite_log("v1.2.3", self.path)
        self.assertEqual((len(d["log"]), d["cut"], d["log"][0]), (L.LINES, 25, "line 25"))

    def test_no_log_says_so(self):
        d = L.suite_log("v1.2.3", os.path.join(self.d, "gone.log"))
        self.assertEqual((d["failed"], d["log"]), ([], []))
        self.assertTrue(d["missing"].startswith("No suite log for v1.2.3"))


if __name__ == "__main__":
    unittest.main()
