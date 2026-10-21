"""The Usage tab's chart numbers (planusage/chart.py): the week and the day views, their lines, where PR Watch's usual
pace pauses and runs out, where the budget line catches up, and the words under them. Pure: made-up points."""
import os
import sys
import time
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from planusage import chart, times  # noqa: E402

START = datetime(2026, 10, 1, 8, 0, tzinfo=timezone.utc)
FOUND = {"week_reset": "2026-10-08T08:00:00+00:00"}
NOW = datetime(2026, 10, 6, 10, 0, tzinfo=timezone.utc)


def points(rate=2.0, hours=4):
    """A stamp and the % of the week used every 15 minutes up to NOW, rising `rate` % an hour."""
    return [(times.stamp(NOW - timedelta(minutes=15 * n)), rate * (hours - n / 4)) for n in range(hours * 4, -1, -1)][:-1]


def build(usage=None, rate=2.0, **more):
    given = {**dict(week=20, window=None, stop_week=None, stop_window=None, resume=False, gap=None), **(usage or {})}
    args = dict(use=rate * 4, one=0.2, minutes=12.0, running=0.0, held=False, **more)
    return chart.build(given, FOUND, points(rate), NOW, args["use"], args["one"], args["minutes"], args["running"], args["held"])


class Views(unittest.TestCase):

    def setUp(self):
        zone = mock.patch.dict(os.environ, {"TZ": "UTC"})
        zone.start()
        self.addCleanup(zone.stop)
        time.tzset()
        self.addCleanup(time.tzset)

    def test_none_without_a_week_budget_or_enough_points(self):
        self.assertIsNone(build(dict(week=None)))
        self.assertIsNone(chart.build({"week": 20}, FOUND, points()[:1], NOW, 1, 0.2, None, 0, False))

    def test_the_week_has_the_budget_line_the_use_and_the_zig_zag(self):
        week = build()["week"]
        self.assertEqual((week["name"], week["ymin"], week["ymax"]), ("Week", 0, 20))
        self.assertEqual(week["budget"][0], [0.0, 0.0])
        self.assertAlmostEqual(week["budget"][-1][1], 20.0, places=1)
        self.assertEqual(len(week["budget"]), 201)
        self.assertIsNone(week["resume"], "the resume row is off")
        self.assertAlmostEqual(week["now"][0], 122 / 168 * 100, places=1)
        self.assertEqual(week["now"][1], 8.0)
        self.assertEqual([tick["label"] for tick in week["xticks"]], ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed", "Thu"], "the start, then each midnight")
        self.assertTrue(week["zig"])
        self.assertIn("pause", [ring["kind"] for ring in week["rings"]])

    def test_it_runs_out_in_the_last_12_hours_and_says_the_pace_and_the_turns(self):
        week = build()["week"]
        self.assertTrue(week["out"], "at 2 % an hour it reaches the budget")
        [text] = [text for text in week["texts"] if text.startswith("runs out")]
        self.assertIn("at its usual pace, 2 % an hour", text)
        self.assertNotIn("then wait", text, "the resume row off: it rides the budget line, no turns")
        self.assertLess(len(week["rings"]), 3, "no pause and go-on every few minutes along the line")
        [text] = [text for text in build(dict(resume=True, gap=1.0))["week"]["texts"] if text.startswith("runs out")]
        self.assertRegex(text, r"passes run (about \d+ h|under 1 h), then wait about \d+ h", "with a gap, a run and a wait")

    def test_a_reset_that_has_passed_draws_no_chart_and_the_day_covers_every_line(self):
        past = chart.build(dict(week=20, resume=False, gap=None), {"week_reset": "2026-10-06T09:00:00+00:00"}, points(), NOW,
                           8.0, 0.2, None, 0, False)
        self.assertIsNone(past, "a failed read still shows the week that ended")
        held = build(dict(resume=True, gap=1.0), rate=2.0)["day"]
        self.assertLessEqual(held["ymin"], min(y for line in (held["used"], held["resume"], held["budget"]) for _, y in line))

    def test_the_resume_row_on_draws_its_line_under_the_budget(self):
        week = build(dict(resume=True, gap=1.0))["week"]
        self.assertEqual(len(week["resume"]), len(week["budget"]))
        for above, under in zip(week["budget"][10:], week["resume"][10:]):
            self.assertAlmostEqual(above[1] - under[1], 1.0, places=2)

    def test_the_budget_line_catches_up_when_the_use_is_ahead_of_it(self):
        past = chart.build(dict(week=20, resume=False, gap=None), FOUND, points(0.5, 4), NOW, 25.0, 0.2, None, 0, False)
        self.assertIsNone(past["week"]["catch"], "past the budget: the line never reaches it")
        ahead = chart.build(dict(week=20, resume=False, gap=None), FOUND, [(times.stamp(NOW - timedelta(hours=1)), 17.9),
                                                                         (times.stamp(NOW), 18.0)], NOW, 18.0, 0.2, None, 0, False)
        catch = ahead["week"]["catch"]
        self.assertTrue(catch and catch["x"] > ahead["week"]["now"][0], "the line catches up with it later")
        self.assertEqual(catch["y"], 18.0)

    def test_the_day_is_this_macs_day_with_the_hours_and_the_next_pause(self):
        day = build()["day"]
        self.assertEqual((day["name"], [tick["label"] for tick in day["xticks"]]),
                         ("Day", ["00", "03", "06", "09", "12", "15", "18", "21"]))
        self.assertTrue(all(0 <= x <= 100 for line in (day["budget"], day["used"]) for x, _ in line))
        self.assertEqual(day["now"][0], round(((NOW.astimezone() - NOW.astimezone().replace(hour=0, minute=0, second=0)).total_seconds() / 86400) * 100, 3))
        [said] = [text for text in day["texts"] if text.startswith("At its usual pace")]
        self.assertRegex(said, r"^At its usual pace: passes keep to the budget line from about \d\d:\d\d\.$")
        [turn] = [text for text in build(dict(resume=True, gap=1.0))["day"]["texts"] if text.startswith("At its usual pace")]
        self.assertRegex(turn, r"passes pause about .*, wait about \d+ h, go on about ")

    def test_with_the_resume_row_off_the_day_says_whether_the_next_pass_fits(self):
        day = build()["day"]
        self.assertIn("next pass fits · about 0.2 % · 12 min · under the budget line", day["texts"])
        full = build(rate=4.5)["day"]
        self.assertIn("next pass does not fit · about 0.2 % · 12 min · over the budget line", full["texts"])
        self.assertFalse([text for text in build(dict(resume=True, gap=1.0))["day"]["texts"] if text.startswith("next pass")])


if __name__ == "__main__":
    unittest.main()
