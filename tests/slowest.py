#!/usr/bin/python3
"""Each test's seconds, so the next cut of the suite's time starts from its slowest tests, not from runs by hand
(DECISIONS.md, "The suite has a budget"). tests/parallel.py runs every job through this file as `python3 -m unittest`
would run it, and each test's time (its setUp and tearDown in it, a class's setUpClass not) goes into the run's counts
folder (PR_WATCH_TEST_COUNTS: one file per process, a line per test; nothing when that is not set). After the tests,
tests/run.sh prints the slowest ones under "== budget": said, never held.

    tests/slowest.py -v <test names>      a job: unittest's run, each test timed
    tests/slowest.py --report <folder>    the run's slowest tests, slowest first
"""
import os
import sys
import time
import unittest

import budget                                         # the run's records: each test's seconds go with its counts

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
TIMES = "times"                                       # <pid>.times in the run's counts folder
SHOWN = 10


class Timed(unittest.TextTestResult):
    """unittest's result, each test's seconds written down as it ends."""

    def startTest(self, test):
        self.started = time.monotonic()
        super().startTest(test)

    def stopTest(self, test):
        super().stopTest(test)
        budget.record(f"{time.monotonic() - self.started:.1f} {test.id()}", of=TIMES)


class Runner(unittest.TextTestRunner):
    resultclass = Timed


def slowest(folder, count=SHOWN):
    """[(seconds, test id)]: the run's `count` slowest tests, slowest first."""
    found = []
    for line in budget.records(folder, of=TIMES):
        try:
            seconds, test = line.split()
            found.append((float(seconds), test))
        except ValueError:                            # a line cut short (the job was stopped while it wrote)
            continue
    return sorted(found, reverse=True)[:count]


def main(args):
    if args[:1] == ["--report"]:
        if len(args) != 2:
            sys.exit(__doc__)
        found = slowest(args[1])
        if found:
            print("     the slowest tests:")
        for seconds, test in found:
            print(f"     {seconds:6.1f} s  {test.removeprefix('tests.')}")
        return 0
    sys.path.insert(0, REPO)                          # the test names are tests.test_x...: as -m unittest finds them
    sys.path.append(os.path.join(REPO, "bin"))       # a feature's own: errors.tests.test_x... (bin/errors/tests/)
    unittest.main(module=None, argv=["python3 -m unittest", *args], testRunner=Runner)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
