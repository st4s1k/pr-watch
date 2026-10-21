"""The Usage tab's limits on the test kit (tests/kit.py): the budget line, which pass is held and until when, the
two stops, the resume row, the first read's defaults and the one notification a day. Seconds: no keychain, no network."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, planread  # noqa: E402
from planusage import limits, share, times  # noqa: E402
from planusage.tests.scene import GOOD, ON, Scene  # noqa: E402

START = datetime(2026, 10, 1, 8, 0, tzinfo=timezone.utc)
RESET = START + timedelta(days=7)


class Line(unittest.TestCase):

    def test_budget_line_starts_at_0_and_ends_at_the_budget(self):
        self.assertAlmostEqual(limits.budget_at(20, START, RESET, START), 0, places=1)
        self.assertAlmostEqual(limits.budget_at(20, START, RESET, RESET), 20, places=3)
        self.assertAlmostEqual(limits.budget_at(20, START, RESET, START + timedelta(days=6)), 20, places=3)
        day = limits.budget_at(20, START, RESET, START + timedelta(hours=12))
        self.assertAlmostEqual(day, 20 / 100 * 100 / 7, delta=0.3, msg="half a day in: twice the calendar's pace")

    def test_a_pass_that_fits_starts(self):
        self.assertTrue(limits.fits(5, 1, 0.5, 8))
        self.assertTrue(limits.fits(5, 1, 2, 8), "exactly the line is under it")
        self.assertFalse(limits.fits(5, 1, 2.1, 8))

    def test_the_default_gap_is_what_the_line_climbs_in_8_hours(self):
        self.assertEqual(limits.default_gap(20), 1.0)
        self.assertEqual(limits.default_gap(50), 2.4)

    def test_until_line_is_the_moment_the_line_reaches_the_need_else_the_reset(self):
        when = limits.until_line(20, START, RESET, 2.0)
        self.assertGreaterEqual(limits.budget_at(20, START, RESET, when), 2.0)
        self.assertLess(limits.budget_at(20, START, RESET, when - timedelta(minutes=1)), 2.0)
        self.assertEqual(limits.until_line(20, START, RESET, 25), RESET)


WEEK_UNITS, WINDOW_UNITS = 10000, 2000                 # what a % costs in the scenes below, units


class Held(Scene):
    """hold.check on a scene: a plan reading, passes with logs, and the units the plan's % cost fixed at 10 000 a % of
    the week and 2 000 a % of the window (the rest of the units are your own sessions')."""

    def scene(self, week=10.0, window=10.0, passes=(), config=None, at="2026-10-06T10:00:00Z",
              week_reset="2026-10-08T08:00:00+00:00", window_reset="2026-10-06T13:00:00+00:00"):
        """passes: (session, kind, % of the week before the window, % of the window) each; the plan's week and window
        are `week` and `window` %."""
        shutil.rmtree(os.path.join(self.claude.name, "projects"), ignore_errors=True)   # one scene at a time
        reading = dict(GOOD, week=week, window=window, week_reset=week_reset, window_reset=window_reset)
        usage = dict(ON["usage"], **(config or {}))
        kit = self.kit(config={"usage": usage}, plan=[reading], at=at)
        week_start = share.period_start(reading, "week")
        window_start = share.period_start(reading, "window") or week_start + timedelta(days=2)   # none: an idle window
        early, inside = times.stamp(week_start + timedelta(hours=1)), times.stamp(window_start + timedelta(hours=1))
        stamped = lambda text: text.replace("Z", ".000Z")  # noqa: E731
        taken_early = taken_window = 0
        for session, kind, before, in_window in passes:
            self.pass_of(kit, session, kind)
            self.log(session, (stamped(early), before * WEEK_UNITS / 5, "claude-opus-5-5"),
                     (stamped(inside), in_window * WINDOW_UNITS / 5, "claude-opus-5-5"))
            taken_early += before * WEEK_UNITS
            taken_window += in_window * WINDOW_UNITS
        self.log("own", (stamped(early), (week * WEEK_UNITS - window * WINDOW_UNITS - taken_early) / 5,
                         "claude-opus-5-5"),
                 (stamped(inside), (window * WINDOW_UNITS - taken_window) / 5, "claude-opus-5-5"))
        kit.routes()["GET", "/api/usage"]({}, kit.state_dir)   # the first read; a reading under 10 % teaches nothing
        files.write_json(os.path.join(kit.state_dir, "usage", "perpoint.json"),
                         {"week": WEEK_UNITS, "window": WINDOW_UNITS})
        return kit

    def held(self, kit, kind="full"):
        return kit.held(kit.config(), kind, kit.clock())

    def test_a_pass_that_fits_starts(self):
        kit = self.scene(passes=[("a", "full", 2.0, 0)], config={"week": 20})
        self.assertIsNone(self.held(kit))

    def test_a_pass_costs_its_kinds_average_else_the_average_of_all(self):
        kit = self.scene(passes=[("a", "full", 4.0, 0), ("b", "checks", 0.1, 0)], config={"week": 5})
        self.assertIsNone(self.held(kit, "checks"), "4.1 used and 0.1 for a failing-check pass fits under 5")
        self.assertEqual(self.held(kit, "full")["limit"], "week budget", "4.1 used and 4.0 for a full review")
        self.assertEqual(self.held(kit, "recheck")["limit"], "week budget", "no pass of its kind: 2.05 for all")

    def test_three_that_do_not_fit_wait_with_their_times(self):
        week_start, reset = START, RESET
        budget = self.scene(at="2026-10-02T08:00:00Z", week=10.0, window=0.0, window_reset=None, config={"week": 20},
                            passes=[("a", "full", 2.0, 0), ("b", "full", 2.0, 0)])
        held = self.held(budget)
        self.assertEqual(held["limit"], "week budget")
        want = limits.until_line(20, week_start, reset, 6.0)
        self.assertEqual(held["until"], times.stamp(want))
        self.assertLess(want, reset)
        self.assertGreater(want, budget.clock())
        window = self.scene(week=10.0, window=10.0, config={"window": 5}, passes=[("a", "full", 0, 2.0),
                                                                             ("b", "full", 0, 2.0)])
        self.assertEqual(self.held(window), {"limit": "5 h window", "until": "2026-10-06T13:00:00Z"})
        stop = self.scene(week=88.0, window=0.0, window_reset=None, config={"stop_week": 90},
                          passes=[("a", "full", 2.0, 0)])
        self.assertEqual(self.held(stop), {"limit": "week stop", "until": "2026-10-08T08:00:00Z"})
        stop = self.scene(week=50.0, window=88.0, config={"stop_window": 90}, passes=[("a", "full", 0, 2.0)])
        self.assertEqual(self.held(stop), {"limit": "5 h stop", "until": "2026-10-06T13:00:00Z"})

    def test_stops_hold_in_the_last_12_h_and_shares_do_not(self):
        late = dict(at="2026-10-08T02:00:00Z", week=50.0, passes=[("a", "full", 4.9, 0)])
        self.assertIsNone(self.held(self.scene(config={"week": 5}, **late)), "the week's last 12 h: no share holds")
        self.assertEqual(self.held(self.scene(config={"stop_week": 52}, **late))["limit"], "week stop")
        cap = dict(at="2026-10-08T02:00:00Z", week=50.0, window=10.0, window_reset="2026-10-08T03:00:00+00:00",
                   passes=[("a", "full", 0, 4.9)])
        self.assertIsNone(self.held(self.scene(config={"window": 5}, **cap)), "the 5 h cap is a share too")
        self.assertEqual(self.held(self.scene(config={"stop_window": 10}, **cap))["limit"], "5 h stop")
        early = dict(late, at="2026-10-07T19:00:00Z")
        self.assertEqual(self.held(self.scene(config={"week": 5}, **early))["limit"], "week budget")

    def test_a_budget_hold_ends_where_the_last_12_h_begin(self):
        kit = self.scene(at="2026-10-07T19:00:00Z", week=50.0, window=0.0, window_reset=None, config={"week": 20},
                         passes=[("a", "full", 19.5, 0)])
        self.assertEqual(self.held(kit), {"limit": "week budget", "until": "2026-10-07T20:00:00Z"},
                         "no share holds from 20:00: not 'until the reset'")

    def test_resume_on_holds_until_under_the_resume_line(self):
        kit = self.scene(at="2026-10-02T08:00:00Z", week=10.0, window=0.0, window_reset=None,
                         config={"week": 20, "resume": True, "gap": 1.0}, passes=[("a", "full", 5.7, 0)])
        line = limits.budget_at(20, START, RESET, kit.clock())
        self.assertGreater(5.7, line - 0.2, "the use is at the line")
        held = self.held(kit)
        self.assertEqual(held["limit"], "week budget")
        until = limits.until_line(20, START, RESET, 5.7 + 1.0)
        self.assertEqual(held["until"], times.stamp(until))
        kit.clock.move(seconds=(until - kit.clock()).total_seconds() - 60)
        self.assertEqual(self.held(kit)["limit"], "week budget", "over the resume line still: no cost counted, held")
        kit.clock.move(minutes=2)
        self.assertIsNone(self.held(kit))
        self.assertEqual(files.read_json(os.path.join(kit.state_dir, "usage", "held.json")), {})

    def test_no_read_no_reading_or_no_units_a_percent_hold_nothing(self):
        off = self.scene(config={"week": 5, "read": False}, passes=[("a", "full", 9.0, 0)])
        self.assertIsNone(self.held(off))
        unread = self.kit(config={"usage": {"read": True, "week": 5}}, plan=[planread.Unread("HTTP 401")])
        self.assertIsNone(self.held(unread))
        fresh = self.scene(config={"week": 5})
        os.remove(os.path.join(fresh.state_dir, "usage", "perpoint.json"))
        self.assertIsNone(self.held(fresh), "no units per % learned yet: nothing to hold")

    def test_what_is_held_is_kept_for_the_tab(self):
        kit = self.scene(passes=[("a", "full", 4.9, 0)], config={"week": 5})
        self.held(kit, "full")
        self.assertEqual(files.read_json(os.path.join(kit.state_dir, "usage", "waits.json"))["full"]["limit"],
                         "week budget")
        kit.close()

    def test_the_tab_gives_the_limits_the_head_and_what_waits(self):
        kit = self.scene(passes=[("a", "full", 4.9, 0)], config={"week": 5, "window": 30, "gap": 0.5})
        asked = lambda: kit.routes()["GET", "/api/usage"]({}, kit.state_dir)[1]  # noqa: E731
        self.assertEqual(asked()["waits"], "", "nothing was held yet")
        self.held(kit)
        answer = asked()
        self.assertEqual(answer["limits"]["week"], 5)
        self.assertEqual((answer["limits"]["window"], answer["limits"]["gap"], answer["limits"]["stop_week"]), (30, 0.5, None))
        self.assertEqual(answer["limits"]["gaps"]["20"], 1.0, "the default gap of each budget the list offers")
        self.assertEqual(answer["head"], "PR Watch: week 5 % of its 5 % · ahead (by now 4 %) · window 0 % of its 30 %")
        self.assertTrue(answer["waits"].startswith("Waits: week budget · goes on about "), answer["waits"])
        kit.clock.move(days=3)
        self.assertEqual(asked()["waits"], "", "its time is over")

    def test_limits_the_page_saved_as_text_read_as_numbers(self):
        self.assertEqual(limits.settings({"week": "20", "window": "", "stop_week": None, "stop_window": "90", "gap": "0.5",
                                          "resume": True}),
                         {"week": 20, "window": None, "stop_week": None, "stop_window": 90, "gap": 0.5, "resume": True})
        kit = self.scene(passes=[("a", "full", 4.9, 0)], config={"week": "5", "window": ""})
        self.assertEqual(self.held(kit)["limit"], "week budget")

    def test_the_tab_gives_the_chart_once_there_are_two_points_and_a_budget(self):
        kit = self.scene(passes=[("a", "full", 2.0, 0)], config={"week": 20})
        asked = lambda: kit.routes()["GET", "/api/usage"]({}, kit.state_dir)[1]["chart"]  # noqa: E731
        self.assertIsNone(asked(), "no point yet")
        for _ in range(3):
            kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
            kit.clock.move(minutes=15)
        drawn = asked()
        self.assertEqual((drawn["week"]["name"], drawn["day"]["name"]), ("Week", "Day"))
        self.assertEqual(drawn["week"]["now"][1], 2.0)

    def test_a_gap_not_set_is_the_default_of_the_budget(self):
        kit = self.scene(config={"week": 20})
        shown = kit.routes()["GET", "/api/usage"]({}, kit.state_dir)[1]["limits"]
        self.assertEqual(shown["gap"], 1.0)
        line = limits.budget_at(20, START, RESET, kit.clock())
        self.assertEqual(shown["resumeAt"], round(line - 1.0, 1), "the resume line now: the budget line less the gap")

    def test_read_turned_on_picks_20_and_90(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {
                "PR_WATCH_CONFIG": os.path.join(folder, "config.json")}):
            kit = self.kit(config={})
            raw = {"state_dir": kit.state_dir, "usage": {"read": True}}
            with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
                json.dump(raw, out)
            kit.fire("save.done", kit.config(), [("usage.read", False, True)])
            with open(os.environ["PR_WATCH_CONFIG"]) as saved:
                got = json.load(saved)["usage"]
            self.assertEqual(got, {"read": True, "week": 20, "window": None, "stop_week": 90, "stop_window": 90})
            plain = {"state_dir": kit.state_dir, "usage": {"read": True, "week": None}}
            with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
                json.dump(plain, out)
            kit.fire("save.done", kit.config(), [("usage.read", False, True), ("usage.week", "20", None)])
            with open(os.environ["PR_WATCH_CONFIG"]) as saved:
                self.assertEqual(json.load(saved), plain, "a save that changed a limit itself is left as it is")
            got["week"] = 10
            got["stop_week"] = None
            with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
                json.dump({"state_dir": kit.state_dir, "usage": got}, out)
            kit.fire("save.done", kit.config(), [("usage.read", False, True)])
            with open(os.environ["PR_WATCH_CONFIG"]) as saved:
                self.assertEqual(json.load(saved)["usage"], got, "a limit that is set stays as it is")

    def test_one_notification_a_day(self):
        kit = self.scene(passes=[("a", "full", 4.9, 0)], config={"week": 5})
        self.held(kit)
        self.held(kit)
        [one] = kit.messages
        self.assertTrue(one["text"].startswith("PR Watch waits for its week budget until about "), one["text"])
        kit.clock.move(hours=26)
        self.held(kit)
        self.assertEqual(len(kit.messages), 2)

    def test_a_running_pass_counts_what_it_still_costs(self):
        kit = self.scene(passes=[("a", "full", 2.0, 0)], config={"week": 5})
        self.assertIsNone(self.held(kit), "2 used and 2 for one more pass fit under 5")
        files.write_json(os.path.join(kit.state_dir, "background", "sessions.json"),
                         {"web-1": {"repo": "web", "pr": 1, "session": "a", "kind": "full",
                                    "startedAt": kit.clock.stamp()}})
        self.assertEqual(self.held(kit)["limit"], "week budget", "the running pass is expected to use 2 more")

    def test_the_week_use_is_kept_every_15_minutes_and_a_new_week_starts_again(self):
        kit = self.scene(passes=[("a", "full", 2.0, 0)])
        path = os.path.join(kit.state_dir, "usage", "series.json")
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        kit.clock.move(minutes=10)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        kit.clock.move(minutes=5)
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual(files.read_json(path)["points"], [["2026-10-06T10:00:00Z", 2.0], ["2026-10-06T10:15:00Z", 2.0]])
        kit.clock.move(days=2)                         # the reading's week has reset: a new one begins
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        self.assertEqual([point[0] for point in files.read_json(path)["points"]], ["2026-10-08T10:15:00Z"])


if __name__ == "__main__":
    unittest.main()
