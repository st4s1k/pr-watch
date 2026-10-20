"""The live week's tenths (usage/tenths.py; the maintainer, 2026-10-13: "can the extrapolated pause line time be more
accurate?"): Anthropic's week is a whole %; each live reading keeps when that whole % last went up, and the gate and
--series add what this Mac used since then over the calibration's units per %, at most x.9; the plain run's % stays
whole; with no rise seen or no calibration, the whole % as before. The Day view's meeting time from it:
dayview.test.ts. A temp folder (usagekit.py): never the live state/.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import sys
import unittest
from datetime import timedelta

from usagekit import DAY, TOOLS, UsageCase, read, write

sys.path.insert(0, os.path.join(TOOLS, "usage"))
import tenths  # noqa: E402


def at(when):
    return when.isoformat()


class Tenths(UsageCase):
    def calibrate(self, per_pct=1000):
        write(os.path.join(self.d, "usage", "usage-calibration.json"), {
            "at": at(self.now), "week_reset": at(self.now + DAY), "window_reset": at(self.now + timedelta(hours=1)),
            "week_per_pct": per_pct, "window_per_pct": per_pct})

    def last(self):
        return json.loads(self.run_usage("--series").stdout)["points"][-1][1]

    def test_a_live_37_that_was_36_an_hour_ago_with_04_used_since_reads_37_4_for_the_gate_and_the_series(self):
        reset = self.now + 7 * DAY * (1 - 0.372)                          # the calendar at 37.2 %
        hour_ago = {"at": at(self.now - timedelta(hours=1)), "to": 37}
        self.rule(points=0)
        self.calibrate()
        self.replies((self.now - timedelta(hours=3), 5000), (self.now - timedelta(minutes=30), 400))
        self.reading(37, reset)                                           # no rise seen yet: 37.0, under the line
        self.assertEqual([self.last(), self.gate()[0]], [37.0, 0])
        self.reading(37, reset, rose=hour_ago)                            # 400 units since 36 → 37: 0.4 %
        self.assertEqual(self.last(), 37.4)
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: 37.4 % of the week is used, the calendar is at 37.2 % (0.2 % ahead)", said)
        said = self.run_usage().stdout                                    # the % shown stays whole; the pace as the gate's
        self.assertIn(" 37 % of the week (resets", said)
        self.assertIn("calendar 37.2 %, 0.2 % ahead, on pace again about", said)
        self.assertIn(", 37.4 % with this Mac's use since it reached 37 % (live, from Anthropic)", said)

    def test_the_pace_words_add_up_from_the_two_numbers_shown_with_one_decimal(self):
        reset = self.now + 7 * DAY * (1 - 0.166)                          # the calendar at 16.6 %
        self.rule(points=0)
        self.calibrate()
        self.replies((self.now - timedelta(minutes=30), 900))             # 0.9 % since it went up to 18
        self.reading(18, reset, rose={"at": at(self.now - timedelta(hours=1)), "to": 18})
        said = self.run_usage().stdout
        self.assertIn("calendar 16.6 %, 2.3 % ahead, on pace again about", said)

    def test_when_the_live_numbers_cannot_be_read_the_last_readings_tenths_stay(self):
        reset = self.now + 3 * DAY
        self.calibrate()
        self.replies((self.now - timedelta(minutes=50), 400), (self.now - timedelta(minutes=5), 100))
        write(os.path.join(self.d, "usage", "usage-anchor.json"), {     # read 10 min ago, 37 % since an hour ago
            "at": at(self.now - timedelta(minutes=10)), "window": 5.0, "window_reset": at(self.now),
            "week": 37.0, "week_reset": at(reset), "rose": {"at": at(self.now - timedelta(hours=1)), "to": 37}})
        self.assertEqual(self.last(), 37.5)                               # 37.4 then, 0.1 since: no live reading

    def test_units_past_a_whole_percent_stop_at_x_9(self):
        self.calibrate()
        self.replies((self.now - timedelta(minutes=30), 2000))            # 2 % since it went up to 37
        self.reading(37, self.now + 3 * DAY, rose={"at": at(self.now - timedelta(hours=1)), "to": 37})
        self.assertEqual(self.last(), 37.9)
        self.assertEqual(tenths.finer(37.0, {"to": 37}, 899, 1000), 37.9)
        self.assertEqual(tenths.finer(37.0, {"to": 37}, 349, 1000), 37.3)   # to one decimal

    def test_no_rise_seen_a_rise_to_another_percent_or_no_calibration_keep_the_whole_percent(self):
        self.replies((self.now - timedelta(minutes=30), 400))
        rose = {"at": at(self.now - timedelta(hours=1)), "to": 37}
        self.reading(37, self.now + 3 * DAY, rose=rose)
        self.assertEqual(self.last(), 37.0)                               # no calibration
        self.calibrate()
        self.reading(37, self.now + 3 * DAY, rose=dict(rose, to=36))
        self.assertEqual(self.last(), 37.0)                               # it went up to 36, not to this 37
        self.assertEqual(tenths.finer(37.0, None, 400, 1000), 37.0)
        self.assertEqual(tenths.finer(37.5, {"to": 37}, 400, 1000), 37.5)   # a % that is not whole: as it is

    def test_each_reading_keeps_when_the_whole_percent_last_went_up(self):
        def risen(was, week, before, seen, rose=None):                    # the two readings' minutes from now
            return tenths.risen(was, week, self.now + timedelta(minutes=before), self.now + timedelta(minutes=seen), rose)
        first = risen(36, 37, -5, 0)                                      # 5 min apart: about halfway
        self.assertEqual(first, {"at": at(self.now - timedelta(minutes=2.5)), "to": 37})
        self.assertEqual(risen(37, 37, 0, 5, first), first)               # still 37
        late = risen(37, 38, 5, 65, first)                                # an hour apart: when it was seen
        self.assertEqual(late, {"at": at(self.now + timedelta(minutes=65)), "to": 38})
        self.assertIsNone(risen(38, 0, 65, 70, late))                     # a new week, a refill

    def test_live_keeps_the_rise_in_the_reading_and_starts_afresh_in_a_new_week(self):
        reset = self.now + 3 * DAY
        anchor = os.path.join(self.d, "usage", "usage-anchor.json")
        write(anchor, {"at": at(self.now - timedelta(minutes=4)), "window": 5.0, "window_reset": at(self.now),
                       "week": 36.0, "week_reset": at(reset)})
        rose = {"at": at(self.now - timedelta(minutes=2)), "to": 37}       # up since the reading 4 min before
        self.assertEqual(self.fetched(37, reset)["rose"], rose)
        self.assertEqual(read(anchor)["rose"], rose)
        self.assertIsNone(self.fetched(37, reset + 7 * DAY)["rose"])      # the same 37 % in a new week: none

    @unittest.skipIf(os.geteuid() == 0, "runs as root: root reads a file with no read rights")
    def test_logs_it_cannot_read_leave_the_whole_percent(self):
        reset = self.now + 7 * DAY * (1 - 0.372)                          # the calendar at 37.2 %
        self.rule(points=0)
        self.calibrate()
        self.replies((self.now - timedelta(minutes=30), 400))
        self.reading(37, reset, rose={"at": at(self.now - timedelta(hours=1)), "to": 37})
        log = os.path.join(self.d, ".claude", "projects", "x", "s.jsonl")
        os.chmod(log, 0)
        self.addCleanup(os.chmod, log, 0o644)
        self.assertEqual(self.gate(), (0, ""))                            # 37 %, under the line: no failure, no wait


if __name__ == "__main__":
    unittest.main()
