"""The builds' curve and the pause curve (usage/curve.py; the maintainer, 2026-10-20: "starting slow ... and then
gradually becoming parallel with the calendar line", "for the pause line the same, it's impossible for it to jump to
pause line first instant of the first day", "from Fri 17:00 (configurable) all the usage can be taken by build"). The
same numbers as the board's tests (curvecases.ts).

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_usagecurve.py'
"""
import importlib.util
import json
import math
import os
import unittest
from datetime import datetime, timedelta

from usagekit import TOOLS


def load(name):
    spec = importlib.util.spec_from_file_location(f"usage_{name}", os.path.join(TOOLS, "usage", f"{name}.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


budget = load("budget")
curve = budget.curve
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "curvecases.ts")) as f:    # the board's tests read it too
    CASES = json.loads(f.read().split("export const CASES = ", 1)[1])

START = datetime(2026, 10, 5, 8, 0).astimezone()                       # a Monday, this Mac's time (no clock change in its week)
RESET = START + timedelta(days=7)
RULE = CASES["rule"]


def at(hours):
    return START + timedelta(hours=hours)


def builds(hours, rule=RULE):
    line = budget.line_maker("auto", rule, [], START, RESET)(at(hours))
    return budget.line_at(line, at(hours))


def cal(hours):
    return 100 * hours / 168


def pause(hours, drop=0.0, rule=RULE, points=5.0):
    return budget.pause_at(cal(hours), points, drop, rule)


class Curves(unittest.TestCase):
    def test_the_fixture_gives_the_same_numbers_as_the_board(self):
        for case in CASES["cases"]:
            h = case["h"]
            self.assertAlmostEqual(builds(h), case["builds"], places=6, msg=h)
            self.assertAlmostEqual(pause(h), case["pause"], places=6, msg=h)
            self.assertAlmostEqual(pause(h, CASES["drop"]), case["resume"], places=6, msg=h)

    def test_the_builds_line_starts_at_0_climbs_at_the_start_and_meets_calendar_under_the_gap(self):
        self.assertAlmostEqual(builds(0), 0, delta=0.01)
        slope = (builds(0.5) - builds(0.25)) / 0.25 * 24                # % a day, near the start
        self.assertAlmostEqual(slope, 5, delta=0.5)
        self.assertAlmostEqual(builds(24), cal(24) - 5, delta=0.1)           # a day on it is parallel
        self.assertAlmostEqual(builds(48), cal(48) - 5, delta=0.1)

    def test_the_pause_line_starts_at_0_and_is_calendar_plus_points_by_a_day(self):
        self.assertEqual(pause(0), 0)
        self.assertAlmostEqual(pause(48), cal(48) + 5, delta=0.1)
        self.assertAlmostEqual(pause(24), cal(24) + 5, delta=0.1)

    def test_a_corner_of_0_is_the_plain_max_and_min(self):
        sharp = dict(RULE, corner=0)
        self.assertEqual(builds(12, sharp), max(5 / 24 * 12, cal(12) - 5))
        self.assertEqual(pause(12, rule=sharp), min(2 * cal(12), cal(12) + 5))

    def test_a_corner_is_kept_from_0_to_1_a_larger_one_reads_as_1(self):
        self.assertEqual(budget.number({"corner": 99}, "corner"), 1.0)
        self.assertEqual(budget.number({"corner": 0.4}, "corner"), 0.4)
        self.assertEqual(budget.number({}, "corner"), 1.0)

    def test_the_builds_have_no_limit_from_the_free_hour_to_the_reset(self):
        self.assertEqual(curve.free_from(5, 17, RESET), at(105))
        self.assertLess(builds(104.99), 100)
        self.assertEqual(builds(105), 100)
        self.assertEqual(builds(167), 100)
        self.assertEqual(curve.free_from(1, 9, RESET), at(1))            # the latest Monday 09:00 before the reset

    def test_softmax_is_safe_with_big_numbers(self):
        self.assertTrue(math.isfinite(curve.softmax(5000, 4000, 0.5)))
        self.assertAlmostEqual(curve.softmax(5000, 4000, 0.5), 5000)
        self.assertEqual(curve.softmin(1, 2, 0), 1)

    def test_first_finds_the_moment_a_rising_test_turns_true(self):
        found = curve.first(lambda t: t >= 3.5, 0.0, 10.0)
        self.assertAlmostEqual(found, 3.5, delta=0.01)
        self.assertIsNone(curve.first(lambda t: False, 0.0, 10.0))

    def test_reaches_is_the_moment_the_curve_gets_there_or_none(self):
        line = budget.line_maker("auto", RULE, [], START, RESET)(at(0))
        found = budget.reaches(line, 20.0)
        self.assertAlmostEqual(budget.line_at(line, found), 20.0, delta=0.01)
        self.assertEqual(budget.reaches(line, 100.0), at(105))            # the free hour: the line is 100 there


if __name__ == "__main__":
    unittest.main()
