"""The usage gate keeps the week on pace (usage/usage.py --gate): a build starts only while the week used, plus what the
builds running still spend and its own cost (--running, --cost), is at or under the pace line plus gate.json's points
(0 by default): room for it; never waits in the last 12 h before the weekly reset, waits at a high % mid-week too,
and after a refill (the week's % drops, the same reset) the line starts again from it; --series gives the week hour
by hour for the dev board's chart in Ghostty. A copy of
usage.py in a temp folder, its reading written beside it (no keychain, no network: a made-up `security` on PATH), a
temp HOME: never the live state/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
DAY = timedelta(days=1)


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(data if isinstance(data, str) else json.dumps(data))


def read(path):
    with open(path) as f:
        return json.load(f)


def hm(at):
    return f"{at.astimezone():%a %H:%M}"


def room(at, now):
    """The time the gate says its room comes: today's without its day."""
    return f"{at.astimezone():%H:%M}" if at.astimezone().date() == now.astimezone().date() else hm(at)


class Gate(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.d)
        for part, name in (("usage", "usage.py"), ("runner", "paths.py")):
            os.makedirs(os.path.join(self.d, part), exist_ok=True)
            shutil.copy(os.path.join(TOOLS, part, name), os.path.join(self.d, part, name))
        write(os.path.join(self.d, "bin", "security"), "#!/bin/bash\nexit 1\n")   # no keychain, so no network
        os.chmod(os.path.join(self.d, "bin", "security"), 0o755)
        self.env = dict(os.environ, HOME=self.d, PATH=os.path.join(self.d, "bin") + ":/usr/bin:/bin")
        self.now = datetime.now(timezone.utc)
        self.state = os.path.join(self.d, "state")

    def reading(self, week, reset):
        """What /usage says now, kept fresh beside usage.py: live() takes it without asking Anthropic."""
        write(os.path.join(self.d, "usage", "usage-live.json"), {
            "at": self.now.isoformat(), "window": 10.0, "window_reset": (self.now + timedelta(hours=2)).isoformat(),
            "week": float(week), "week_reset": reset.isoformat()})

    def rule(self, **rule):
        write(os.path.join(self.state, "gate.json"), rule)

    def run_usage(self, *args):
        return subprocess.run([sys.executable, os.path.join(self.d, "usage", "usage.py"), *args],
                              capture_output=True, text=True, env=self.env)

    def gate(self, *figures):
        r = self.run_usage("--gate", *figures)
        return r.returncode, r.stderr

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
        self.rule(points=0)
        self.reading(49.7, reset)                                         # room for one 0.2 % build
        self.assertEqual(self.gate("--cost", "0.2", "--running", "0"), (0, ""))   # the first: nothing runs yet
        rc, said = self.gate("--cost", "0.2", "--running", "0.2")         # the second counts the first one's build
        self.assertEqual(rc, 2)
        self.assertIn("Build waits for room: 50 % of the week is used, the calendar is at 50 % (on pace).", said)
        self.assertIn("The builds running still need about 0.2 % and this one about 0.2 %.", said)
        self.assertIn(f"Room about {room(start + 7 * DAY * 0.501, self.now)}, no pause from", said)   # the line at 50.1 %
        rc, said = self.gate("--cost", "0.2", "--running", "0.4")         # the third: both builds running
        self.assertEqual(rc, 2)
        self.assertIn(f"Room about {room(start + 7 * DAY * 0.503, self.now)}, no pause from", said)

    def test_a_build_that_fits_under_the_line_starts(self):
        reset = self.now + 3.5 * DAY
        self.rule(points=1)                                               # the line at 51 %
        self.reading(50, reset)
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.4"), (0, ""))   # its top at 50.9 %
        self.assertEqual(self.gate("--cost", "0.5", "--running", "0.6")[0], 2)      # at 51.1 %
        self.assertEqual(self.gate()[0], 0)                               # no figures: the week alone, as before

    def test_figures_it_cannot_read_count_as_none_and_points_still_come_first(self):
        reset = self.now + 3.5 * DAY
        self.reading(52.5, reset)                                         # no gate.json: the points given, 3
        self.assertEqual(self.gate("3", "--cost", "x", "--running", "-4")[0], 0)   # read as 0 and 0: 52.5 under 53
        self.assertEqual(self.gate("3", "--cost", "x", "--running", "1")[0], 2)    # 53.5 over 53

    def test_the_points_are_the_slack_above_the_line_and_none_by_default(self):
        reset = self.now + 3.5 * DAY
        self.reading(55, reset)
        self.rule(points=6)
        self.assertEqual(self.gate()[0], 0)
        self.rule(points=3)
        rc, said = self.gate()
        self.assertEqual(rc, 2)
        self.assertIn("(5 % ahead, 3 % allowed)", said)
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
        live = os.path.join(self.d, "usage", "usage-live.json")
        refill = os.path.join(self.state, "usage-refill.json")

        def fetched(week, week_reset, last_week=80):
            """live() with a new reading after the last one at last_week %, the same reset unless said."""
            if os.path.exists(live):
                os.remove(live)                                           # the kept reading: live() would take it
            write(anchor, {"at": (self.now - timedelta(minutes=10)).isoformat(), "window": 5.0,
                           "window_reset": self.now.isoformat(), "week": last_week, "week_reset": reset.isoformat()})
            code = ("import sys; sys.path.insert(0, sys.argv[1]); import usage as U; from datetime import datetime\n"
                    "U.fetch = lambda: {'window': 1.0, 'window_reset': sys.argv[2], 'week': float(sys.argv[3]),"
                    " 'week_reset': sys.argv[4]}\n"
                    "print(U.live(datetime.fromisoformat(sys.argv[5]))['week'])")
            r = subprocess.run([sys.executable, "-c", code, os.path.join(self.d, "usage"), self.now.isoformat(),
                                str(week), week_reset.isoformat(), self.now.isoformat()],
                               capture_output=True, text=True, env=self.env)
            self.assertEqual(r.stdout.strip(), str(float(week)), r.stderr)

        fetched(3, reset + timedelta(seconds=1))                          # the same reset, give or take a second
        self.assertEqual(read(refill), {"at": self.now.isoformat(), "week_reset": (reset + timedelta(seconds=1)).isoformat()})
        os.remove(refill)
        fetched(3, reset + 7 * DAY)                                       # a new week: no refill
        fetched(81, reset)                                                # the week goes on
        fetched(79.5, reset)                                              # a point's wobble
        fetched(38, reset, last_week=40)                                  # a small dip
        self.assertFalse(os.path.exists(refill))

    def replies(self, *spent):
        """A session log under the temp HOME: (when, units) each, as output tokens (5 units each)."""
        lines = [json.dumps({"timestamp": at.isoformat(), "requestId": f"r{i}", "message": {
            "id": f"m{i}", "model": "claude-opus", "usage": {"output_tokens": units / 5}}}) for i, (at, units) in enumerate(spent)]
        write(os.path.join(self.d, ".claude", "projects", "x", "s.jsonl"), "\n".join(lines) + "\n")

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

    def test_the_series_hour_by_hour_ends_at_the_week_as_the_board_shows_it(self):
        reset = self.now + 3.5 * DAY                                      # the week started 84 h ago
        self.assertEqual(json.loads(self.run_usage("--series").stdout), {})   # no numbers: nothing to draw
        self.reading(40, reset)
        self.replies((self.now - 2 * DAY, 100000), (self.now - timedelta(hours=1.5), 300000))
        got = json.loads(self.run_usage("--series").stdout)
        at = dict((x, y) for x, y in got["points"][:-1])                  # by % of the week's time, an hour apart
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


if __name__ == "__main__":
    unittest.main()
