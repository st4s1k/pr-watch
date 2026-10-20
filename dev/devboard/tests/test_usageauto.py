"""The "auto (daily)" choice of "Builds may use" (gate.json "mode": "auto-daily"; usage/workday.py, usage/budget.py; the maintainer,
2026-10-15: "is there an auto mode as well that calculates how much to distribute in percentages", then "yes"): it learns
the maintainer's work day from the last 4 weeks, keeps that for each work day left, and gives the builds the rest on an
even line to the reset. A copy of usage/ in a temp folder, a temp HOME and state/ (usagekit.py): never the live ones.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_usageauto.py'
"""
import importlib.util
import json
import os
import subprocess
import sys
import unittest
from datetime import datetime, time, timedelta

from usagekit import DAY, TOOLS, UsageCase, read, write

_spec = importlib.util.spec_from_file_location("usage_budget", os.path.join(TOOLS, "usage", "budget.py"))
budget = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(budget)
sys.path.insert(0, os.path.join(TOOLS, "usage"))                           # pieces.py imports budget.py by its name ...
import pieces  # noqa: E402
sys.path.remove(os.path.join(TOOLS, "usage"))                              # ... and the path goes again: PR Watch's tests have a budget.py too
sys.modules.pop("budget", None)

PR_WATCH_PROJECT = "-Users-x-tickets--pr-watch-checkouts--a-1"


def local(*when):
    return datetime(*when).astimezone()


class WorkDay(UsageCase):
    def noon(self, back):
        """Noon this Mac's time, `back` days before today."""
        return datetime.combine(self.now.astimezone().date() - timedelta(days=back), time(12)).astimezone()

    def learn(self):
        """auto's gate once, with a live week: the day it learned, as usage/usage-workday.json keeps it."""
        self.reading(50, self.now + 3.5 * DAY)
        self.assertIn(self.gate()[0], (0, 2))
        return read(os.path.join(self.d, "usage", "usage-workday.json"))

    def test_the_work_day_is_your_own_and_pr_watch_s_mon_to_fri_over_4_weeks(self):
        write(os.path.join(self.d, "usage", "usage-calibration.json"), {"week_per_pct": 10000.0})   # 10000 units: 1 %
        self.rule(mode="auto-daily")
        weekday = next(b for b in range(2, 9) if self.noon(b).weekday() < 5)
        own = [(self.noon(b), 50000 if self.noon(b).weekday() >= 5 else 10000) for b in range(1, 29)]   # 28 whole days
        mine = [r for r in own if r[0] != self.noon(weekday)]
        self.log("-Users-x-pr-watch", "me", *mine, (self.noon(29), 90000), (self.now, 90000))   # too old, and today
        self.log(PR_WATCH_PROJECT, "p1", (self.noon(weekday), 10000))
        self.runner("r1", self.now - 5 * DAY)
        self.log("-Users-x-pr-watch", "r1", (self.noon(weekday), 90000))                      # a runner's: left out
        learned = self.learn()
        self.assertEqual(learned["date"], f"{self.now.astimezone():%Y-%m-%d}")
        self.assertAlmostEqual(learned["day"], 1.0, places=6)                                  # 20 work days, 1 % each
        other = next(b for b in range(1, 29) if b != weekday and self.noon(b).weekday() < 5)
        self.log("-Users-x-pr-watch", "me", *mine, (self.noon(other), 10000))
        self.assertAlmostEqual(self.learn()["day"], 1.0, places=6)                             # the same day: the file
        write(os.path.join(self.d, "usage", "usage-workday.json"), {"date": "2000-01-01", "day": 9.0})
        self.assertGreater(self.learn()["day"], 1.0)                                           # another day: again

    def test_with_no_calibration_there_is_no_learned_day(self):
        self.rule(mode="auto-daily")
        self.log("-Users-x-pr-watch", "me", (self.noon(3), 10000))
        self.reading(50, self.now + 3.5 * DAY)
        self.gate()
        self.assertFalse(os.path.exists(os.path.join(self.d, "usage", "usage-workday.json")))


class AutoLine(UsageCase):
    def test_auto_keeps_the_work_day_times_the_work_days_left(self):
        reset = local(2026, 10, 19, 8, 0)                                  # a Monday
        kept = lambda *now: budget.kept({"mode": "auto-daily"}, local(*now), reset, 7.6)
        self.assertAlmostEqual(kept(2026, 10, 15, 17, 0), 15.2)            # Thu: Thu, Fri
        self.assertEqual(kept(2026, 10, 17, 9, 0), 0)                      # Sat
        self.assertEqual(kept(2026, 10, 19, 7, 0), 0)                      # the reset's own Monday never counts
        self.assertEqual(budget.kept({"mode": "auto-daily"}, local(2026, 10, 15, 17, 0), reset), 16)   # no day yet: 8
        self.assertEqual(budget.kept({"mode": "auto-daily"}, local(2026, 10, 19, 9, 0), local(2026, 10, 26, 8, 0), 30), 100)

    def test_auto_s_line_is_what_is_left_spread_evenly_to_the_reset(self):
        reset, at = local(2026, 10, 26, 8, 0), local(2026, 10, 22, 17, 0)   # Thu 17:00: the day began Thu 08:00
        walk = [(local(2026, 10, 21, 12, 0), 3.0), (local(2026, 10, 22, 7, 0), 4.0), (local(2026, 10, 22, 12, 0), 6.0)]
        week = [(local(2026, 10, 21, 12, 0), 20.0), (local(2026, 10, 22, 7, 0), 30.0), (local(2026, 10, 22, 12, 0), 35.0)]
        d0 = local(2026, 10, 22, 8, 0)
        line = budget.auto_line(7.5, walk, week, at, reset)                 # kept: Thu, Fri: 15 %
        self.assertEqual([line.at0, line.y0, line.end], [d0, 4.0, local(2026, 10, 23, 8, 0)])
        self.assertAlmostEqual(line.per_sec * (reset - d0).total_seconds(), 100 - 30 - 15)
        maker = budget.line_maker("auto-daily", {"mode": "auto-daily"}, walk, d0, reset, week, 7.5)
        self.assertEqual(maker(at), line)
        full = budget.auto_line(7.5, walk, [(local(2026, 10, 22, 7, 0), 90.0)], at, reset)
        self.assertEqual(full.per_sec, 0)                                   # nothing left: not under 0
        self.assertEqual(budget.auto_line(7.5, walk, week, reset + timedelta(minutes=2), reset).per_sec, 0)   # past the reset

    def test_a_gate_asks_for_the_top_the_kept_share_leaves(self):
        g = budget.gate(10.0, 85.0, budget.Line(local(2026, 10, 22, 8, 0), 10.0, 0.0, None), local(2026, 10, 22, 9, 0),
                        local(2026, 10, 26, 8, 0), 0.0, top=80)
        self.assertTrue(g["full"])


class AutoGate(UsageCase):
    def week(self, reset, used):
        """The builds 20 % (20000 units two days ago), the maintainer's own 30 % (1.5 days ago), the week at `used` %, and
        the work day learned as 1 % (so the share kept is 5 % at most, on any weekday)."""
        self.runner("b1", self.now - 3 * DAY)
        self.log("-Users-x-pr-watch", "b1", (self.now - 2 * DAY, 20000))
        self.log("-Users-x-pr-watch", "me", (self.now - 1.5 * DAY, 30000))
        write(os.path.join(self.d, "usage", "usage-workday.json"), {"date": f"{self.now.astimezone():%Y-%m-%d}", "day": 1.0})
        self.reading(used, reset)
        self.rule(mode="auto-daily")

    def test_auto_waits_over_its_line_and_says_until_the_reset_when_nothing_is_left(self):
        reset = self.now + 3.5 * DAY
        self.week(reset, 50)
        self.assertEqual(self.gate(), (0, ""))                              # the builds are under their line
        rc, said = self.gate("--cost", "14")                                # their line is under 32 %: 20 + 14 is over
        self.assertEqual(rc, 2)
        self.assertIn("their line is at ", said)
        self.assertIn("% a day: what is left over the time to the reset", said)
        self.assertNotIn("lifts it for today", said)                        # no override
        write(os.path.join(self.state, "gate-override"), f"{self.now.astimezone():%Y-%m-%d}\n")
        self.assertEqual(self.gate("--cost", "14")[0], 2)                   # today's override does not lift it
        reset = self.now + timedelta(hours=6)                               # the week's last 12 h: still waits
        self.week(reset, 100)
        rc, said = self.gate("--cost", "1")                                 # a cost: at exactly 100 % with none, the week is not over
        self.assertEqual(rc, 2)
        self.assertIn("nothing is left for the builds this week", said)
        self.assertIn(f"builds wait until {reset.astimezone():%a %H:%M}.", said)

    def test_auto_is_the_pace_words_with_the_day_it_keeps(self):
        self.week(self.now + 3.5 * DAY, 50)
        said = self.run_usage().stdout
        self.assertIn(" % a day), you about 1.0 % a work day", said)
        self.assertNotIn("no pause", said.splitlines()[1])

    def test_the_pace_words_give_no_room_time_when_the_kept_share_is_the_reason(self):
        self.week(self.now + 3.5 * DAY, 99)                                 # past 100 % less what is kept, on any weekday
        self.assertNotIn("on pace again", self.run_usage().stdout.splitlines()[1])


class Pieces(UsageCase):
    """Auto (daily)'s line in pieces: a recalculation starts a piece from where the line stands, the past never moves."""
    RESET = local(2026, 10, 26, 8, 0)                                      # a Monday

    def piece(self, at, y0, per_sec, day):
        return {"at": at, "y0": y0, "per_sec": per_sec, "day": day}

    def test_a_work_day_change_at_noon_keeps_the_line_before_it_and_starts_the_new_slope_from_the_line_there(self):
        thu8, noon = local(2026, 10, 22, 8, 0), local(2026, 10, 22, 12, 0)
        first = self.piece(thu8, 4.0, 0.001, 1.0)
        week = [(local(2026, 10, 22, 7, 0), 30.0), (noon, 35.0)]
        made = pieces.update([first], [], week, noon, self.RESET, 2.0)
        self.assertEqual(made[0], first)                                    # the past stays
        new = made[1]
        self.assertEqual([new["at"], new["day"]], [noon, 2.0])
        self.assertAlmostEqual(new["y0"], 4.0 + 0.001 * 4 * 3600)           # the line's value at noon
        kept = budget.kept({"mode": "auto-daily"}, noon, self.RESET, 2.0)   # Thu, Fri: 4 %
        self.assertAlmostEqual(new["per_sec"] * (self.RESET - noon).total_seconds(), 100 - 35 - kept)
        line_for = pieces.line_for(made, self.RESET)
        self.assertEqual(line_for(local(2026, 10, 22, 11, 0)), budget.Line(thu8, 4.0, 0.001, noon))
        self.assertEqual(line_for(local(2026, 10, 22, 13, 0)).at0, noon)
        self.assertEqual(pieces.update(made, [], week, noon, self.RESET, 2.0), made)       # nothing new: the same

    def test_a_day_start_missed_gets_its_own_piece_from_the_builds_use_then(self):
        wed8, thu8 = local(2026, 10, 21, 8, 0), local(2026, 10, 22, 8, 0)
        walk = [(local(2026, 10, 22, 1, 0), 6.0)]
        week = [(local(2026, 10, 22, 1, 0), 20.0)]
        made = pieces.update([self.piece(wed8, 1.0, 0.001, 1.0)], walk, week, local(2026, 10, 22, 10, 0), self.RESET, 1.0)
        self.assertEqual([p["at"] for p in made], [wed8, thu8])
        self.assertEqual(made[1]["y0"], 6.0)                                # the builds' own use at the day's start
        first = pieces.update([], walk, week, local(2026, 10, 22, 10, 0), self.RESET, 1.0)
        self.assertEqual([p["at"] for p in first], [thu8])                  # no pieces yet: this day's

    def test_before_the_first_piece_the_line_is_flat_and_another_week_starts_fresh(self):
        thu8 = local(2026, 10, 22, 8, 0)
        line = pieces.line_for([self.piece(thu8, 4.0, 0.001, 1.0)], self.RESET)(local(2026, 10, 21, 12, 0))
        self.assertEqual([line.y0, line.per_sec], [4.0, 0.0])
        path = os.path.join(self.d, "pieces.json")
        start = self.RESET - 7 * DAY
        pieces.save(path, self.RESET, start, [self.piece(thu8, 4.0, 0.001, 1.0)], [])
        self.assertEqual(pieces.load(path, self.RESET, start)[0]["at"], thu8)
        self.assertEqual(pieces.load(path, self.RESET + 7 * DAY, start), [])  # a new week's reset
        self.assertEqual(pieces.load(path, self.RESET, local(2026, 10, 22, 10, 0)), [])   # a refill: the line starts again
        self.assertEqual(pieces.load(os.path.join(self.d, "none.json"), self.RESET, start), [])

    def test_the_gate_keeps_the_pieces_in_a_state_file_and_writes_it_only_when_a_piece_is_new(self):
        reset = self.now + 3.5 * DAY
        self.runner("b1", self.now - 3 * DAY)
        write(os.path.join(self.d, "usage", "usage-workday.json"), {"date": f"{self.now.astimezone():%Y-%m-%d}", "day": 1.0})
        self.reading(50, reset)
        self.rule(mode="auto-daily")
        path = os.path.join(self.state, "gate-pieces.json")
        self.assertEqual(self.gate()[0], 0)
        kept = read(path)
        self.assertEqual(len(kept["pieces"]), 1)
        old = os.stat(path).st_mtime_ns
        self.gate()
        self.assertEqual(os.stat(path).st_mtime_ns, old)                    # the same pieces: not written again
        write(os.path.join(self.d, "usage", "usage-workday.json"), {"date": f"{self.now.astimezone():%Y-%m-%d}", "day": 2.0})
        self.gate()
        two = read(path)["pieces"]
        self.assertEqual(len(two), 2)                                       # the day changed: a piece from now on
        self.assertEqual(two[0], kept["pieces"][0])                         # the first one as it was
        self.assertEqual(two[1]["day"], 2.0)


class PiecesGate(UsageCase):
    """The pieces file through the gate: a refill starts it again; a read that failed adds nothing to it."""
    def setUp(self):
        super().setUp()
        self.reset = self.now + 3.5 * DAY
        self.runner("b1", self.now - 3 * DAY)
        write(os.path.join(self.d, "usage", "usage-workday.json"), {"date": f"{self.now.astimezone():%Y-%m-%d}", "day": 1.0})
        self.reading(50, self.reset)
        self.rule(mode="auto-daily")
        self.path = os.path.join(self.state, "gate-pieces.json")

    def test_a_refill_starts_the_pieces_again(self):
        old = {"at": (self.now - timedelta(hours=3)).isoformat(), "y0": 18.0, "per_sec": 0.0001, "day": 1.0}
        write(self.path, {"week_reset": self.reset.isoformat(), "start": (self.reset - 7 * DAY).isoformat(), "pieces": [old]})
        refill = self.now - timedelta(hours=1)
        write(os.path.join(self.state, "usage-refill.json"), {"at": refill.isoformat(), "week_reset": self.reset.isoformat()})
        self.gate()
        kept = read(self.path)
        self.assertEqual(kept["start"], refill.isoformat())
        self.assertNotIn(18.0, [p["y0"] for p in kept["pieces"]])           # last week's piece did not carry over

    def test_a_read_that_failed_makes_no_piece_and_leaves_the_file(self):
        old = {"at": (self.now - timedelta(hours=30)).isoformat(), "y0": 18.0, "per_sec": 0.0001, "day": 1.0}
        write(self.path, {"week_reset": self.reset.isoformat(), "start": (self.reset - 7 * DAY).isoformat(), "pieces": [old]})
        before = os.stat(self.path).st_mtime_ns
        code = ("import sys; sys.path.insert(0, sys.argv[1]); import usage as U\n"
                "U.week_rows = lambda now: None\n"
                "U.main(['--gate'])")
        r = subprocess.run([sys.executable, "-c", code, os.path.join(self.d, "usage")], capture_output=True, text=True, env=self.env)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(os.stat(self.path).st_mtime_ns, before)            # no day's piece made from nothing


class AutoCurveGate(UsageCase):
    """gate.json's "auto": the builds' curve (usage/curve.py), no pieces file."""
    def week(self, reset, **rule):
        """The week at 50 %, the builds 20 % of it (20000 units two days ago), the maintainer's 30 %."""
        self.reading(50, reset)
        self.rule(mode="auto", **rule)
        self.runner("b1", self.now - 3 * DAY)
        self.log("-Users-x-pr-watch", "b1", (self.now - 2 * DAY, 20000))
        self.log("-Users-x-pr-watch", "me", (self.now - 1.5 * DAY, 30000))

    def test_a_gate_json_saying_auto_gets_the_curve_and_its_words(self):
        self.week(self.now + 3.5 * DAY)                                     # the calendar at 50 %, the line near 45 %
        self.assertEqual(self.gate(), (0, ""))                              # the builds 20 %: under the line
        said = self.run_usage().stdout.splitlines()[1]
        self.assertRegex(said, r"builds 20\.0 % of their 4\d\.\d % \(5\.0 % under the calendar\)")
        self.assertNotIn("no pause", said)
        self.assertFalse(os.path.exists(os.path.join(self.state, "gate-pieces.json")))

    def test_the_builds_wait_over_the_curve_say_so_and_run_free_from_the_free_hour(self):
        self.week(self.now + 3.5 * DAY)
        rc, said = self.gate("--cost", "30")                                # 20 + 30 over the line (45 %), the week under 100 %
        self.assertEqual(rc, 2)
        self.assertIn("their line is at 45.0 % (5.0 % under the calendar)", said)
        self.assertIn("Room about", said)
        free = self.now.astimezone().replace(minute=0, second=0, microsecond=0) - timedelta(hours=1)
        self.rule(mode="auto", free_day=free.isoweekday(), free_hour=free.hour)   # free since an hour ago
        self.assertEqual(self.gate("--cost", "30"), (0, ""))
        self.assertIn("they have no limit until", self.run_usage().stdout)
        rc, said = self.gate("--cost", "60")                                # the week itself is still 100 %
        self.assertEqual(rc, 2)
        self.assertIn("past 100 %", said)


if __name__ == "__main__":
    unittest.main()
