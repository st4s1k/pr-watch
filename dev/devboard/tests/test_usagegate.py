"""The usage gate keeps the week on pace (usage/usage.py --gate): a build starts only while the week used, plus what the
builds running still spend and its own cost (--running, --cost), is at or under the pace line plus gate.json's points
(0 by default): room for it; once the week went over that line, only once it is under the resume line, gate.json's
gap (5 by default) under it, worked out again at every ask from the week's course (replies over time, the calendar
moving on: nothing remembered); never waits in the last 12 h before the weekly reset, waits at a high % mid-week too,
and after a refill (the week's % drops, the same reset) the line starts again from it; --series gives the week hour
by hour for the dev board's chart in Ghostty. A copy of usage.py in a temp folder, its reading written beside it (no
keychain, no network: a made-up `security` on PATH), a temp HOME: never the live state/ (usagekit.py).

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import unittest
from datetime import datetime, timedelta

from usagekit import DAY, UsageCase, read, write


def hm(at):
    return f"{at.astimezone():%a %H:%M}"


def room(at, now):
    """The time the gate says its room comes: today's without its day."""
    return f"{at.astimezone():%H:%M}" if at.astimezone().date() == now.astimezone().date() else hm(at)


class Gate(UsageCase):
    def test_under_the_line_a_build_starts_over_it_it_waits(self):
        reset = self.now + 3.5 * DAY                                      # the calendar at 50 %
        self.rule(points=0)
        self.reading(49, reset)
        self.assertEqual(self.gate(), (0, ""))
        self.reading(55, reset)
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        back = reset - 7 * DAY + 7 * DAY * 0.55                           # where the line reaches 55 %
        self.assertIn("55 % of the week is used, the calendar is at 50 % (5 % ahead).", said)
        self.assertIn(f"Room about {room(back, self.now)}, no pause from {hm(reset - timedelta(hours=12))}.", said)

    def test_three_runners_at_the_line_each_with_a_small_build_one_starts_the_others_wait_for_room(self):
        reset = self.now + 3.5 * DAY                                      # the calendar at 50 %
        start = reset - 7 * DAY
        self.rule(points=0, resume=False)                                 # the fit check: the resume line off
        self.reading(49.7, reset)                                         # room for one 0.2 % build
        self.assertEqual(self.gate("--cost", "0.2", "--running", "0"), (0, ""))   # the first: nothing runs yet
        rc, said = self.gate("--cost", "0.2", "--running", "0.2")         # the second counts the first one's build
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: 49.7 % of the week is used, the calendar is at 50 % (on pace).", said)
        self.assertIn("The builds running still need about 0.2 % and this one about 0.2 %.", said)
        self.assertIn(f"Room about {room(start + 7 * DAY * 50.1 / 100, self.now)}, no pause from", said)   # the line at 50.1 %
        rc, said = self.gate("--cost", "0.2", "--running", "0.4")         # the third: both builds running
        self.assertEqual(rc, 2)
        self.assertIn(f"Room about {room(start + 7 * DAY * 0.503, self.now)}, no pause from", said)

    def test_a_build_that_fits_under_the_line_starts(self):
        reset = self.now + 3.5 * DAY
        self.rule(points=1, resume=False)                                 # the line at 51 %, the fit check
        self.reading(50, reset)
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.4"), (0, ""))   # its top at 50.9 %
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.6")[0], 2)      # at 51.1 %
        self.assertEqual(self.gate()[0], 0)                               # no figures: the week alone, as before
        self.rule(points=1)                                               # the resume line on: no cost counted (the
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.6"), (0, ""))   # maintainer: "disable that fit check")

    def test_figures_it_cannot_read_count_as_none_and_points_still_come_first(self):
        reset = self.now + 3.5 * DAY
        self.reading(52.5, reset)                                         # no gate.json: the points given, 3
        self.assertEqual(self.gate("3", "--cost", "x", "--running", "-4")[0], 0)   # read as 0 and 0: 52.5 under 53
        self.assertEqual(self.gate("3", "--cost", "x", "--running", "1")[0], 0)    # the resume line on: no cost counted
        self.rule(points=3, resume=False)
        self.assertEqual(self.gate("--cost", "x", "--running", "1")[0], 2)         # the fit check: 53.5 over 53

    def test_the_points_are_the_slack_above_the_line_and_none_by_default(self):
        reset = self.now + 3.5 * DAY
        self.reading(55, reset)
        self.rule(points=6)
        self.assertEqual(self.gate()[0], 0)
        self.rule(points=3)
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn("(5 % ahead, 3 % allowed, 0 % to go on after a pause)", said)   # waits from now: the resume line
        os.remove(os.path.join(self.state, "gate.json"))                  # no gate.json: 0 points
        self.reading(51, reset)
        self.assertEqual(self.gate()[0], 2)

    def test_the_last_12_hours_never_wait(self):
        self.rule(points=0)
        self.reading(99, self.now + timedelta(hours=6))
        self.assertEqual(self.gate(), (0, ""))
        self.assertEqual(self.gate("--cost", "5", "--running", "5"), (0, ""))   # however big the builds
        self.assertIn("no pause now (the week's last 12 h)", self.run_usage().stdout)

    def test_a_high_week_mid_week_still_waits(self):
        self.rule(points=15)                                              # the old rule: no pause from 85 %
        self.reading(90, self.now + 3.5 * DAY)
        self.assertEqual(self.gate()[0], 2)
        self.rule(points=15, on=False)                                    # switched off: never
        self.assertEqual(self.gate(), (0, ""))

    def test_the_line_restarts_from_a_refill(self):
        reset = self.now + 3.5 * DAY
        refill = self.now - timedelta(hours=12)                           # the line at 12.5 % now
        write(os.path.join(self.state, "usage-refill.json"), {"at": refill.isoformat(), "week_reset": reset.isoformat()})
        self.rule(points=0)
        self.reading(10, reset)
        self.assertEqual(self.gate()[0], 0)
        self.reading(20, reset)                                           # under the week's 50 %, over the refill's line
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn(f"Room about {room(refill + (reset - refill) * 0.2, self.now)}", said)
        self.assertIn(f"since the refill of {hm(refill)}", self.run_usage().stdout)
        write(os.path.join(self.state, "usage-refill.json"),              # a refill of last week: the week's line
              {"at": (refill - 7 * DAY).isoformat(), "week_reset": (reset - 7 * DAY).isoformat()})
        self.assertEqual(self.gate()[0], 0)

    def test_a_drop_with_the_same_reset_records_a_refill(self):
        reset = self.now + 3.5 * DAY
        anchor = os.path.join(self.d, "usage", "usage-anchor.json")
        refill = os.path.join(self.state, "usage-refill.json")

        def fetched(week, week_reset, last_week=80):
            """live() with a new reading after the last one at last_week %, the same reset unless said."""
            write(anchor, {"at": (self.now - timedelta(minutes=10)).isoformat(), "window": 5.0,
                           "window_reset": self.now.isoformat(), "week": last_week, "week_reset": reset.isoformat()})
            self.assertEqual(self.fetched(week, week_reset)["week"], float(week))

        fetched(3, reset + timedelta(seconds=1))                          # the same reset, give or take a second
        self.assertEqual(read(refill), {"at": self.now.isoformat(), "week_reset": (reset + timedelta(seconds=1)).isoformat()})
        os.remove(refill)
        fetched(3, reset + 7 * DAY)                                       # a new week: no refill
        fetched(81, reset)                                                # the week goes on
        fetched(79.5, reset)                                              # a point's wobble
        fetched(38, reset, last_week=40)                                  # a small dip
        self.assertFalse(os.path.exists(refill))

    def test_after_a_refill_the_estimates_and_the_calibration_count_from_it(self):
        reset = self.now + 3.5 * DAY
        refill = self.now - timedelta(hours=12)                           # the line at 12.5 % now
        self.rule(points=0)
        self.replies((self.now - DAY, 100000), (self.now - timedelta(hours=1), 10000))
        cal = os.path.join(self.d, "usage", "usage-calibration.json")
        write(cal, {"at": self.now.isoformat(), "week_reset": reset.isoformat(),
                    "window_reset": (self.now + timedelta(hours=1)).isoformat(), "week_per_pct": 1000, "window_per_pct": 1000})
        self.assertEqual(self.gate()[0], 2)                               # no live numbers: 110 % used, the line at 50 %
        write(os.path.join(self.state, "usage-refill.json"), {"at": refill.isoformat(), "week_reset": reset.isoformat()})
        self.assertEqual(self.gate()[0], 0)                               # 10 % since the refill, the line at 12.5 %
        self.reading(10, reset)                                           # live: the calibration counts from the refill
        self.run_usage()
        self.assertEqual(read(cal)["week_per_pct"], 1000)

    def test_on_pace_again_only_before_the_last_12_hours_else_from_when_no_pause(self):
        reset = self.now + timedelta(hours=13)
        self.rule(points=0)
        self.reading(99, reset)                                           # on pace again 1.7 h before the reset
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertNotIn("Room about", said)
        self.assertIn(f"(7 % ahead). No pause from {hm(reset - timedelta(hours=12))}.", said)

    def week(self, calendar, *used):
        """The week with its calendar now at `calendar` %, and its use over time: (calendar %, % of the week used) each,
        as replies at those moments (1000 units a %), the live reading their sum; its reset. The same use with a later
        `calendar` is the same week looked at later."""
        start = self.now - 7 * DAY * calendar / 100
        self.replies(*((start + 7 * DAY * at / 100, pct * 1000) for at, pct in used))
        self.reading(sum(pct for _, pct in used), start + 7 * DAY)
        return start + 7 * DAY

    def test_crossed_during_a_build_with_nobody_looking_the_next_ask_waits_for_the_resume_line(self):
        held = os.path.join(self.state, "gate-held.json")
        build = ((30, 20), (33, 20), (36, 17))                            # a long build: 57 % by the calendar's 36 %
        self.rule(points=10, gap=5)                                       # pause 10 over the calendar, go on 5 over
        reset = self.week(50, *build)                                     # nobody asked since: the pause line at 60 %
        rc, said = self.gate()
        self.assertEqual(rc, 2)                                           # over the resume line, 55 %: it waits
        back = reset - 7 * DAY + 7 * DAY * 0.52                           # where the resume line reaches 57 %
        self.assertIn("57 % of the week is used, the calendar is at 50 % (7 % ahead, 10 % allowed, 5 % to go on after"
                      " a pause).", said)
        self.assertIn(f"Room about {room(back, self.now)}, no pause from", said)
        self.assertTrue(os.path.exists(held))                             # told to the board
        os.remove(held)
        self.assertIn(f"on pace again about {hm(back)}", self.run_usage().stdout)   # the board's minute read: the same
        self.assertTrue(os.path.exists(held))
        self.week(53, *build)                                             # later: the resume line at 58 %
        self.assertEqual(self.gate(), (0, ""))
        self.assertFalse(os.path.exists(held))
        self.week(53, *build, (52.5, 2.5))                                # 59.5 %: over the resume line, under the
        self.assertEqual(self.gate(), (0, ""))                            # pause line: a new wait starts only over it

    def test_the_pause_moved_below_the_use_waits_until_the_resume_line_reaches_it(self):
        held = os.path.join(self.state, "gate-held.json")
        steady = ((20, 20), (40, 20), (48, 13))                           # 53 % by the calendar's 48 %
        self.rule(points=10)
        self.week(50, *steady)
        self.assertEqual(self.gate(), (0, ""))                            # never 10 over the calendar
        self.rule(points=2)                                               # moved below the use: the pause at 52 %, the
        self.assertEqual(self.gate()[0], 2)                               # resume line at the calendar (5 under 2: 0)
        os.remove(held)                                                   # nothing remembered
        self.week(52, *steady)                                            # later: under the pause line (54 %), over the
        rc, said = self.gate()                                            # resume line (52 %)
        self.assertEqual(rc, 2)
        self.assertIn("(1 % ahead, 2 % allowed, 0 % to go on after a pause).", said)
        self.week(53.5, *steady)                                          # the calendar past 53 %
        self.assertEqual(self.gate(), (0, ""))

    def test_the_resume_line_is_5_under_by_default_and_off_builds_go_on_at_the_pause_line(self):
        held = os.path.join(self.state, "gate-held.json")
        build = ((30, 20), (33, 20), (36, 17))                            # 57 % by the calendar's 36 %
        self.rule(points=10)                                              # no gap given: 5
        self.week(51.5, *build)
        self.assertEqual(self.gate()[0], 2)                               # over 56.5 %
        self.week(52.5, *build)
        self.assertEqual(self.gate(), (0, ""))                            # under 57.5 %
        self.rule(points=10, gap=5, resume=False)                         # the switch off: the pause line now
        self.week(46, *build)
        self.assertEqual(self.gate()[0], 2)                               # over 56 %
        self.assertTrue(os.path.exists(held))
        self.week(48, *build)
        self.assertEqual(self.gate(), (0, ""))                            # under 58 %, though over 53 %
        self.assertFalse(os.path.exists(held))
        self.rule(points=10, gap=5)                                       # on again: the same course waits
        self.assertEqual(self.gate()[0], 2)

    def test_the_gate_off_and_the_weeks_last_12_hours_never_wait_whatever_the_course(self):
        held = os.path.join(self.state, "gate-held.json")
        self.rule(points=10, gap=5, on=False)
        reset = self.week(50, (30, 20), (33, 20), (36, 17))               # waits with the gate on
        write(held, {"since": self.now.isoformat(), "week_reset": reset.isoformat()})
        self.assertEqual(self.gate(), (0, ""))
        self.assertFalse(os.path.exists(held))                            # the board told
        write(held, {"since": self.now.isoformat(), "week_reset": reset.isoformat()})
        self.run_usage()
        self.assertFalse(os.path.exists(held))                            # by the minute's read too
        late = ((60, 80), (90, 19))                                       # 99 % by the calendar's 90 %
        self.rule(points=3)                                               # the resume line at the calendar
        self.week(100 - 13 / 1.68, *late)                                 # 13 h before the reset: waits
        self.assertEqual(self.gate()[0], 2)
        self.week(100 - 6 / 1.68, *late)                                  # 6 h before it: never
        self.assertEqual(self.gate(), (0, ""))
        self.assertFalse(os.path.exists(held))

    def test_after_a_refill_the_course_and_its_line_start_from_it(self):
        reset = self.now + 3.5 * DAY
        refill = self.now - timedelta(hours=12)                           # the line from it: 12.5 % now
        write(os.path.join(self.state, "usage-refill.json"), {"at": refill.isoformat(), "week_reset": reset.isoformat()})
        self.rule(points=10, gap=5)
        self.replies((self.now - 2 * DAY, 40000), (self.now - timedelta(hours=10), 10000),
                     (self.now - timedelta(hours=8), 10000))
        self.reading(20, reset)                                           # 20 % since the refill: over its line's 14 %
        rc, said = self.gate()                                            # 8 h ago (from the week's start, 45 %: never)
        self.assertEqual(rc, 2)                                           # over the resume line now, 17.5 %
        self.assertIn("(8 % ahead, 10 % allowed, 5 % to go on after a pause)", said)
        self.assertIn(f"Room about {room(refill + (reset - refill) * 0.15, self.now)}", said)

    def test_the_series_every_15_minutes_ends_at_the_week_as_the_board_shows_it(self):
        reset = self.now + 3.5 * DAY                                      # the week started 84 h ago
        self.assertEqual(json.loads(self.run_usage("--series").stdout), {})   # no numbers: nothing to draw
        self.reading(40, reset)
        self.replies((self.now - 2 * DAY, 100000), (self.now - timedelta(hours=1.5), 300000))
        got = json.loads(self.run_usage("--series").stdout)
        at = dict((x, y) for x, y in got["points"][:-1])                  # by % of the week's time, 15 min apart
        self.assertEqual(got["points"][1][0], round(0.25 / 168 * 100, 2))
        self.assertEqual([at[0.0], at[round(35 / 168 * 100, 2)], at[round(36 / 168 * 100, 2)]], [0, 0, 10])
        self.assertEqual([at[round(82 / 168 * 100, 2)], at[round(83 / 168 * 100, 2)]], [10, 40])
        self.assertEqual(got["points"][-1], [50.0, 40.0])                # now: the week's 40 %
        self.assertEqual([got["from"], got["opens"]], [0.0, round(156 / 168 * 100, 2)])
        self.assertEqual(got["days"], [f"{(reset - 7 * DAY + d * DAY).astimezone():%a}" for d in range(7)])
        self.assertEqual(datetime.fromisoformat(got["start"]), reset - 7 * DAY)   # the Day view's hours count from it
        write(os.path.join(self.state, "usage-refill.json"), {"at": (self.now - DAY).isoformat(), "week_reset": reset.isoformat()})
        got = json.loads(self.run_usage("--series").stdout)
        self.assertEqual(got["from"], round(60 / 168 * 100, 2))         # after a refill: from it, the replies since
        self.assertEqual([got["points"][0], got["points"][-1]], [[got["from"], 0], [50.0, 40.0]])

    def the_week_with_builds(self, reset):
        """A week of 100000 units, 40 % used: the runners' sessions 40000 (a build and its subagent in the clone, a
        doctor, a tools build in its own folder), PR Watch's 20000, the maintainer's own 40000."""
        clone, tools, checkout = "-Users-x-pr-watch", "-Users-x-pr-watch-tools-wt-runner", "-Users-x-tickets--pr-watch-checkouts--a-1"
        self.runner("b1", self.now - 2 * DAY)
        self.runner("d1", self.now - 2 * DAY, "doctor")
        self.runner("t1", self.now - DAY)
        self.runner("old", reset - 7 * DAY - timedelta(hours=13))       # named before the week (12 h before it counts)
        self.log(clone, "b1", (self.now - 2 * DAY, 20000))
        self.log(clone, "b1/subagents/agent-a", (self.now - DAY, 10000))
        self.log(clone, "d1", (self.now - DAY, 5000))
        self.log(tools, "t1", (self.now - DAY, 5000))
        self.log(clone, "me", (self.now - 1.5 * DAY, 30000))               # the maintainer's own, in the clone too
        self.log(clone, "old", (self.now - 1.5 * DAY, 10000))
        self.log(checkout, "p1", (self.now - DAY, 20000))
        self.reading(40, reset)

    def test_the_builds_own_use_is_the_runners_sessions_by_their_ids_with_their_agents(self):
        reset = self.now + 3.5 * DAY                                      # the week started 84 h ago: now at 50 %
        self.the_week_with_builds(reset)
        got = json.loads(self.run_usage("--series").stdout)
        self.assertEqual([len(got["builds"]), got["builds"][0][0]], [len(got["points"]), got["points"][0][0]])   # at the same x
        at = dict((x, y) for x, y in got["builds"][:-1])
        self.assertEqual([at[round(35 / 168 * 100, 2)], at[round(36 / 168 * 100, 2)]], [0, 8])   # the build, 2 days ago
        self.assertEqual(at[round(60 / 168 * 100, 2)], 16)               # its subagent, the doctor, the tools build
        self.assertEqual([got["builds"][-1], got["prwatch"], got["points"][-1]], [[50.0, 16.0], 8.0, [50.0, 40.0]])
        said = self.run_usage().stdout.splitlines()[-1]
        self.assertTrue(said.startswith("builds 16.0 % of the week since "), said)
        self.assertTrue(said.endswith("(the runners' own sessions) · PR Watch 8.0 %"), said)


class Budget(UsageCase):
    """The gate's budget mode (gate.json "budget"; usage/budget.py): the builds alone, against their own even line."""

    week_with_builds = Gate.the_week_with_builds

    def test_the_builds_wait_by_their_own_use_against_their_line_never_for_the_rest(self):
        held = os.path.join(self.state, "gate-held.json")
        reset = self.now + 3.5 * DAY                                      # the calendar at 50 %
        start = reset - 7 * DAY
        self.week_with_builds(reset)
        self.reading(60, reset)                                           # 10 % ahead: the builds 24 %, PR Watch 12 %
        self.rule(points=0)
        self.assertEqual(self.gate()[0], 2)                               # the pause line holds everyone's use
        self.rule(points=0, budget=50)                                    # their line at 25 %
        self.assertEqual(self.gate(), (0, ""))
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.4"), (0, ""))   # their top at 24.9 %
        rc, said = self.gate("--cost", "0.5", "--running", "0.6")         # at 25.1 %
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: the builds used 24 % of the week, their budget line is at 25 % (50 % at the"
                      " reset). The builds running still need about 0.6 % and this one about 0.5 %.", said)
        self.assertIn(f"Room about {room(start + 7 * DAY * 25.1 / 50, self.now)}, no pause from "
                      f"{hm(reset - timedelta(hours=12))}.", said)
        self.assertFalse(os.path.exists(held))                            # the builds' own use is under their line
        self.rule(points=0, budget=40, resume=True)                       # their line at 20 %: they wait, costs or not
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn("the builds used 24 % of the week, their budget line is at 20 % (40 % at the reset). Room about "
                      f"{room(start + 7 * DAY * 0.6, self.now)}", said)
        self.assertTrue(os.path.exists(held))                             # told to the board
        self.assertIn(f"builds 24.0 % of their 40 %, on pace again about {hm(start + 7 * DAY * 0.6)}, no pause from",
                      self.run_usage().stdout)
        self.rule(points=0, budget=40, on=False)                          # the gate off: never
        self.assertEqual(self.gate(), (0, ""))
        self.assertFalse(os.path.exists(held))

    def test_the_builds_wait_when_the_week_would_pass_100_and_never_in_its_last_12_hours(self):
        reset = self.now + timedelta(hours=13)                            # the calendar at 92 %: their line at 55 %
        self.week_with_builds(reset)
        self.reading(99, reset)                                           # the builds 39.6 %: under it
        self.rule(budget=60)
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.4"), (0, ""))
        rc, said = self.gate("--cost", "0.5", "--running", "0.6")         # 100.1 %
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: 99 % of the week is used, and the builds would take it past 100 %. The "
                      "builds running still need about 0.6 % and this one about 0.5 %. No pause from", said)
        self.rule(budget=0)                                               # no budget at all: waits till the last 12 h
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn(f"their budget line is at 0 % (0 % at the reset). No pause from {hm(reset - timedelta(hours=12))}", said)
        reset = self.now + timedelta(hours=6)
        self.reading(99, reset)
        self.assertEqual(self.gate("--cost", "5", "--running", "5"), (0, ""))   # the week's last 12 h: never

    def test_the_budget_line_starts_again_from_a_refill_and_counts_the_builds_since(self):
        reset = self.now + 3.5 * DAY
        refill = self.now - timedelta(hours=12)                           # their line from it: 40 % of 12/96, 5 % now
        write(os.path.join(self.state, "usage-refill.json"), {"at": refill.isoformat(), "week_reset": reset.isoformat()})
        self.week_with_builds(reset)                                      # all before the refill
        self.runner("b2", self.now - timedelta(hours=7))
        self.log("-Users-x-pr-watch", "b2", (self.now - timedelta(hours=6), 10000))
        self.log("-Users-x-pr-watch", "me2", (self.now - timedelta(hours=8), 10000))
        self.reading(10, reset)                                           # the builds 5 % since the refill
        self.rule(budget=40)
        self.assertEqual(self.gate(), (0, ""))
        rc, said = self.gate("--cost", "1")
        self.assertEqual(rc, 2)
        self.assertIn(f"the builds used 5 % of the week, their budget line is at 5 % (40 % at the reset). The builds "
                      f"running still need about 0.0 % and this one about 1.0 %. Room about "
                      f"{room(refill + (reset - refill) * 6 / 40, self.now)}", said)

    def test_a_wait_is_worked_out_again_from_the_builds_own_course(self):
        held = os.path.join(self.state, "gate-held.json")
        reset = self.now + 3.5 * DAY
        start = reset - 7 * DAY
        self.runner("b1", start)
        self.log("-Users-x-pr-watch", "b1", (start + 7 * DAY * 0.3, 20000))       # 20 % by the calendar's 30 %
        self.log("-Users-x-pr-watch", "me", (start + 7 * DAY * 0.1, 30000))
        self.reading(50, reset)                                           # the builds 20 %
        self.rule(budget=30)                                              # their line at 9 % then, 15 % now: waits since
        self.assertEqual(self.gate()[0], 2)
        step = start + timedelta(hours=50.5)                              # the course's first step after it (50.4 h)
        self.assertEqual(read(held)["since"], step.isoformat())          # where they went over
        self.rule(budget=40)                                              # their line at 20 % now: under it again
        self.assertEqual(self.gate(), (0, ""))
        self.assertFalse(os.path.exists(held))


class Keep(UsageCase):
    """gate.json's "keep": a share of the week kept for the maintainer's own work (the maintainer, 2026-10-15: "keep an
    eye on the usage, I want at least 20% left for my own use"), before every other rule."""

    def test_a_build_waits_while_the_week_and_the_builds_pass_100_less_the_keep(self):
        reset = self.now + 3.5 * DAY                                      # the calendar at 50 %: the pause line at 90 %
        self.rule(points=40, resume=False, keep=20)
        self.reading(79, reset)                                           # 79 + 1.5 over 80
        rc, said = self.gate("--cost", "1", "--running", "0.5")
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: 79 % of the week is used; 20 % is kept for your own work. The builds "
                      "running still need about 0.5 % and this one about 1.0 %.", said)
        self.reading(77, reset)                                           # 77 + 1.5 under it
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5"), (0, ""))

    def test_the_keep_holds_whatever_else_is_set(self):
        reset = self.now + 3.5 * DAY
        self.reading(79, reset)
        self.rule(points=40, on=False, keep=20)                           # the Gate switch off
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5")[0], 2)
        self.rule(points=0, budget=80, keep=20)                           # budget mode: the builds' own use is 0
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5")[0], 2)
        write(os.path.join(self.state, "gate-override"), self.now.astimezone().strftime("%Y-%m-%d"))
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5")[0], 2)   # today's override too
        self.reading(79, self.now + timedelta(hours=6))                   # the week's last 12 h too
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5")[0], 2)

    def test_no_keep_or_its_switch_off_the_gate_as_before(self):
        reset = self.now + 3.5 * DAY
        self.reading(79, reset)
        self.rule(points=40, on=False)
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5"), (0, ""))
        self.rule(points=40, on=False, keep=20, keep_on=False)            # the keep box's switch off
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5"), (0, ""))
        self.rule(points=40, on=False, keep="x")                          # not a number: none
        self.assertEqual(self.gate("--cost", "1", "--running", "0.5"), (0, ""))


if __name__ == "__main__":
    unittest.main()
