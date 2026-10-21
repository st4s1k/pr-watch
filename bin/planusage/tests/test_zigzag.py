"""The chart's zig-zag (planusage/zigzag.py): PR Watch's usual pace, the climb to the pause line, the wait for the go-on
line, the last 12 hours that hold nothing, and where the week runs out. Pure numbers: milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from planusage import zigzag  # noqa: E402

QUARTER = 0.25 * zigzag.HOUR                           # 15 minutes, in % of the week's time


class Pace(unittest.TestCase):

    def test_the_usual_pace_is_the_median_of_the_steps_with_use(self):
        points = [(i * QUARTER, y) for i, y in enumerate([0, 0.1, 0.1, 0.3, 0.3, 0.3, 0.9])]   # % of the week used
        # steps: 0.1, 0, 0.2, 0, 0, 0.6 per quarter hour -> 0.4, 0, 0.8, 0, 0, 2.4 an hour; the idle ones are left out
        self.assertAlmostEqual(zigzag.usual_pace(points), 0.8)

    def test_no_use_or_no_points_is_no_pace(self):
        self.assertIsNone(zigzag.usual_pace([(0, 0), (QUARTER, 0), (2 * QUARTER, 0)]))
        self.assertIsNone(zigzag.usual_pace([(0, 0)]))


class Path(unittest.TestCase):

    def run_it(self, now, rate=1.0, pause=lambda x: 10 + x / 10, go_on=lambda x: 9 + x / 10, budget=20, free=92.8, held=False):
        return zigzag.zigzag(now, rate, pause, go_on, budget, free, held)

    def test_it_climbs_to_the_pause_line_waits_for_the_go_on_line_and_climbs_again(self):
        found = self.run_it((50, 5))
        kinds = [kind for kind, _ in found["turns"]]
        self.assertEqual(kinds[:3], ["pause", "go on", "pause"])
        meets = found["meets"]
        self.assertAlmostEqual(found["path"][1][1], 10 + meets / 10, places=1, msg="it stops on the pause line")
        flat = [(a, b) for a, b in zip(found["path"], found["path"][1:]) if a[1] == b[1]]
        self.assertTrue(flat, "a wait is a flat part")
        self.assertEqual(found["back"], flat[0][1], "where the first wait ends")

    def test_the_last_12_hours_hold_nothing_and_the_week_runs_out_at_the_budget(self):
        found = self.run_it((95, 15))
        self.assertIsNone(found["meets"])
        self.assertAlmostEqual(found["path"][-1][1], 20)
        self.assertEqual(found["out"], found["path"][-1][0])
        self.assertGreater(found["out"], 95)

    def test_nothing_runs_out_when_the_week_ends_first(self):
        found = self.run_it((50, 5), rate=0.01)
        self.assertIsNone(found["out"])
        self.assertEqual(found["path"][-1][0], 100.0)

    def test_with_no_go_on_line_of_its_own_it_rides_the_pause_line_without_turns(self):
        found = zigzag.zigzag((50, 5), 1.0, lambda x: 10 + x / 10, lambda x: 10 + x / 10, 20, 92.8, False, rides=True)
        self.assertEqual([kind for kind, _ in found["turns"]], ["pause"], "one meeting, then along the line")
        self.assertLess(len(found["path"]), 400)
        ridden = [point for point in found["path"] if point[0] > found["meets"] + 1 and point[0] < 90]
        self.assertTrue(all(abs(y - (10 + x / 10)) < 0.01 for x, y in ridden))

    def test_it_starts_flat_while_the_passes_wait_now(self):
        found = self.run_it((50, 15.5), held=True, pause=lambda x: 15.5, go_on=lambda x: 14 + x / 50)
        self.assertEqual(found["path"][1][1], 15.5)
        self.assertEqual(found["turns"][0][0], "go on")
        self.assertIsNotNone(found["back"])


if __name__ == "__main__":
    unittest.main()
