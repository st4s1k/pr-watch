"""The Usage tab's read on the test kit (tests/kit.py): what it hooks, that the plan is never read while the switch is
off, that a reading is kept 5 minutes, what a failed read says and reports, and PR Watch's share in % of the plan.
Seconds: no keychain, no network (the kit's fake plan), the logs in a temporary Claude folder."""
import json
import os
import sys
import tempfile
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import planread  # noqa: E402
from errors import api as errors  # noqa: E402
from planusage import api, share, words  # noqa: E402
from reviews import api as reviews  # noqa: E402
from kit import Kit  # noqa: E402

GOOD = {"week": 37.0, "week_reset": "2026-10-08T08:00:00+00:00", "window": 52.0,
        "window_reset": "2026-10-06T13:00:00+00:00"}
ON = {"usage": {"read": True}}


class Plugin(unittest.TestCase):

    def setUp(self):
        self.claude = tempfile.TemporaryDirectory()
        self.addCleanup(self.claude.cleanup)
        for patch in (mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.claude.name, "TZ": "UTC"}),):
            patch.start()
            self.addCleanup(patch.stop)
        time.tzset()
        self.addCleanup(time.tzset)

    def kit(self, config=ON, plan=(GOOD,)):
        kit = Kit(config=config, plan=list(plan)).plug(errors, api)
        self.addCleanup(kit.close)
        return kit

    def get(self, kit):
        status, answer = kit.routes()["GET", "/api/usage"]({}, kit.state_dir)
        self.assertEqual(status, 200)
        return answer

    def log(self, name, *replies):
        """A Claude Code log of these replies, each (time, output tokens, model)."""
        folder = os.path.join(self.claude.name, "projects", "-some-folder")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, f"{name}.jsonl"), "w") as out:
            for number, (stamp, tokens, model) in enumerate(replies):
                out.write(json.dumps({"type": "assistant", "requestId": f"r{number}", "timestamp": stamp,
                                      "message": {"id": f"m{number}", "model": model, "content": [],
                                                  "usage": {"output_tokens": tokens}}}) + "\n")

    def pass_of(self, kit, session, kind="full", model="opus"):
        reviews.session_started(kit.config(), {"tmux": f"pr-{session}", "session": session, "repo": "web", "pr": 1,
                                               "kind": kind, "model": model, "effort": "high"}, kit.clock(), "review")

    def test_it_hooks_routes_and_settings(self):
        kit = self.kit()
        self.assertEqual({point: len(hooks) for point, hooks in kit.hooks.items() if point in ("routes", "settings")},
                         {"routes": 2, "settings": 2}, "errors' and its own")
        self.assertEqual(sorted(path for _, path in kit.routes() if "usage" in path), ["/api/usage"])
        self.assertEqual(kit.settings()["usage"], {"read": False})

    def test_read_off_never_calls_the_keychain(self):
        kit = self.kit(config={})
        self.log("a", ("2026-10-05T10:00:00.000Z", 1000, "claude-opus-5-5"),
                 ("2026-09-20T10:00:00.000Z", 1000, "claude-opus-5-5"))
        self.pass_of(kit, "a")
        answer = self.get(kit)
        self.assertEqual(kit.plan.calls, 0)
        self.assertFalse(answer["read"])
        self.assertEqual(answer["lines"], ["PR Watch this week on this Mac: 1 pass · 5 K units",
                                           "Turn on the read to see your plan and this in %."])
        self.assertEqual(answer["kinds"], [], "no rows until the read is on")

    def test_read_off_and_nothing_run_says_so(self):
        answer = self.get(self.kit(config={}))
        self.assertEqual(answer["lines"], ["PR Watch ran no pass this week on this Mac.", words.TURN_ON])
        self.assertEqual(answer["kinds"], [])

    def test_a_reading_is_kept_five_minutes(self):
        kit = self.kit(plan=[GOOD, dict(GOOD, week=40.0)])
        self.assertEqual(self.get(kit)["lines"][0],
                         "Your whole week: 37 % used · resets Thu 08:00 · 5 h window 52 % · read 10:00")
        kit.clock.move(minutes=4)
        self.get(kit)
        self.assertEqual(kit.plan.calls, 1)
        kit.clock.move(minutes=2)
        self.assertIn("40 % used", self.get(kit)["lines"][0])
        self.assertEqual(kit.plan.calls, 2)
        self.assertEqual(sorted(os.listdir(os.path.join(kit.state_dir, "usage"))), ["perpoint.json", "plan.json"])
        with open(os.path.join(kit.state_dir, "usage", "plan.json")) as kept:
            self.assertEqual(sorted(json.load(kept)), ["at", "week", "week_reset", "window", "window_reset"])

    def reported(self, kit):
        return [record for record in errors.read_errors(kit.state_dir) if record["source"] == "usage"]

    def test_a_failed_read_counts_on_for_an_hour_then_says_why_and_one_errors_line(self):
        kit = self.kit(plan=[GOOD, planread.Unread("HTTP 401")])
        self.get(kit)
        kit.clock.move(minutes=10)
        answer = self.get(kit)
        self.assertIn("estimated", answer["lines"][0])
        self.assertIsNone(answer["failed"])
        self.assertEqual(self.reported(kit), [])
        kit.clock.move(minutes=1)
        self.get(kit)
        self.assertEqual(kit.plan.calls, 2, "a failed read is not tried again for 5 minutes")
        kit.clock.move(minutes=59)
        answer = self.get(kit)
        self.assertEqual(answer["failed"], "Can't read your plan since 10:00: HTTP 401")
        kit.clock.move(minutes=10)
        self.get(kit)
        [record] = self.reported(kit)
        self.assertEqual((record["message"], record["severity"]), ("Can't read your Claude plan's usage", "warning"))
        kit.plan.answers = [GOOD]
        kit.plan.calls = 0
        kit.clock.move(minutes=10)
        self.assertIsNone(self.get(kit)["failed"])
        self.assertTrue(self.reported(kit)[0].get("recoveredAt"), "a good read after marks it working again")

    def test_no_reading_ever_says_since_the_first_failed_read(self):
        kit = self.kit(plan=[planread.Unread("not logged in to Claude Code")])
        self.assertEqual(self.get(kit)["failed"], "Can't read your plan since 10:00: not logged in to Claude Code")
        kit.clock.move(minutes=40)
        self.assertEqual(self.get(kit)["failed"], "Can't read your plan since 10:00: not logged in to Claude Code")

    def test_a_window_with_no_reset_time_is_no_window_and_breaks_nothing(self):
        idle = dict(GOOD, window=0.0, window_reset=None)
        kit = self.kit(plan=[idle, planread.Unread("HTTP 429")])
        self.log("own", ("2026-10-04T10:00:00.000Z", 14000, "claude-opus-5-5"))
        self.assertIn("5 h window 0 % ", self.get(kit)["lines"][-1])
        kit.clock.move(minutes=10)
        answer = self.get(kit)
        self.assertEqual(answer["lines"][-1].split(" · ")[2], "5 h window 0 %", "estimated: still no window")

    def test_a_reset_that_passes_while_a_read_fails_starts_the_period_again(self):
        soon = dict(GOOD, window=52.0, window_reset="2026-10-06T10:30:00+00:00")
        kit = self.kit(plan=[dict(soon, week=10.0), planread.Unread("HTTP 401")])
        self.pass_of(kit, "a")
        self.log("a", ("2026-10-05T10:00:00.000Z", 800, "claude-opus-5-5"),        # 4 000 units of the old window
                 ("2026-10-06T10:35:00.000Z", 200, "claude-opus-5-5"))             # 1 000 units after its reset
        self.log("own", ("2026-10-04T10:00:00.000Z", 18400, "claude-opus-5-5"),
                 ("2026-10-06T06:00:00.000Z", 20000, "claude-opus-5-5"))           # 100 000 units, in the old window
        self.get(kit)
        kit.clock.move(minutes=40)
        lines = self.get(kit)["lines"]
        self.assertNotIn("resets 10:30", lines[-1], "the window's reset is past; the week's is a week on")
        self.assertIn("5 h window 0.5 %", lines[-1], "1 000 units of the new window, a % being about 1 940")

    def test_nothing_used_is_0_not_under_a_tenth(self):
        self.assertEqual([words.percent(0.0), words.percent(0.04), words.percent(0.5), words.percent(1.5)],
                         ["0", "under 0.1", "0.5", "2"])

    def test_pr_watch_share_counts_replies_since_the_reset(self):
        kit = self.kit(plan=[dict(GOOD, week=8.0, window=8.0), dict(GOOD, week=10.0, window=10.0)])
        self.pass_of(kit, "a")
        self.log("a", ("2026-09-30T10:00:00.000Z", 10000, "claude-opus-5-5"),      # before the week's start: left out
                 ("2026-10-05T10:00:00.000Z", 1200, "claude-opus-5-5"),            # 6 000 units
                 ("2026-10-06T09:00:00.000Z", 800, "claude-opus-5-5"))             # 4 000 units, in the window
        self.log("own", ("2026-10-04T10:00:00.000Z", 14800, "claude-opus-5-5"),    # your own sessions: 74 000 units
                 ("2026-10-06T09:30:00.000Z", 3200, "claude-opus-5-5"))            # 16 000 units, in the window
        self.assertNotIn("PR Watch:", " ".join(self.get(kit)["lines"]), "no units per % learned from 8 %")
        self.assertEqual(share.learned(kit.state_dir), {"week": None, "window": None})
        kit.clock.move(minutes=6)
        lines = self.get(kit)["lines"]
        self.assertEqual(share.learned(kit.state_dir), {"week": 10000.0, "window": 2000.0})
        self.assertEqual(lines[0], "PR Watch: about 1 % of your week on this Mac, 2 % of the window")

    def test_one_row_per_kind_with_passes_model_share(self):
        kit = self.kit(plan=[dict(GOOD, week=10.0, window=10.0)])
        for session, kind, model, tokens in (("a", "full", "opus", 1000), ("b", "full", "opus", 1000),
                                             ("c", "checks", "sonnet", 2000), ("d", None, "opus", 1000)):
            self.pass_of(kit, session, kind, model)
            self.log(session, ("2026-10-05T10:00:00.000Z", tokens, "claude-opus-5-5"))
        self.log("own", ("2026-10-04T10:00:00.000Z", 15000, "claude-opus-5-5"))   # 75 000 of the 100 000 units
        self.assertEqual(self.get(kit)["kinds"], [
            {"label": "Full review of others' PRs", "facts": "2 passes · Opus", "share": "1 %"},
            {"label": "Failing-check pass", "facts": "1 pass · Sonnet", "share": "1 %"},
            {"label": "Auto-fix and tickets", "facts": "1 pass · Opus", "share": "0.5 %"}])


class TheRead(unittest.TestCase):
    """core/planread.py with the keychain and the network replaced: the reasons it gives."""

    def read(self, keychain, answer):
        found = mock.Mock(stdout=keychain)
        with mock.patch.object(planread.subprocess, "run", return_value=found), \
                mock.patch.object(planread.urllib.request, "urlopen", side_effect=answer):
            return planread.read()

    def test_it_gives_the_numbers_or_says_why_not(self):
        login = json.dumps({"claudeAiOauth": {"accessToken": "tok"}})
        usage = {"five_hour": {"utilization": 52, "resets_at": "W"}, "seven_day": {"utilization": 37, "resets_at": "K"}}
        answer = mock.MagicMock()
        answer.__enter__.return_value.read.return_value = json.dumps(usage).encode()
        self.assertEqual(self.read(login, [answer]), {"week": 37.0, "week_reset": "K", "window": 52.0,
                                                      "window_reset": "W"})
        answer.__enter__.return_value.read.return_value = b"{}"
        for keychain, failure, why in ((login, planread.urllib.error.HTTPError("u", 401, "x", {}, None), "HTTP 401"),
                                       (login, planread.urllib.error.URLError("down"), "no network"),
                                       (login, [answer], "the answer changed"), ("", [answer], "not logged in to Claude Code")):
            with self.subTest(why=why), self.assertRaises(planread.Unread) as raised:
                self.read(keychain, failure)
            self.assertEqual(raised.exception.why, why)

    def test_a_window_with_no_reset_is_none_and_a_week_with_none_is_a_changed_answer(self):
        login = json.dumps({"claudeAiOauth": {"accessToken": "tok"}})

        def answer(window, week):
            found = mock.MagicMock()
            found.__enter__.return_value.read.return_value = json.dumps({"five_hour": window, "seven_day": week}).encode()
            return [found]
        idle = {"utilization": None, "resets_at": None}
        self.assertEqual(self.read(login, answer(idle, {"utilization": 3, "resets_at": "K"})),
                         {"week": 3.0, "week_reset": "K", "window": 0.0, "window_reset": None})
        with self.assertRaises(planread.Unread) as raised:
            self.read(login, answer(idle, idle))
        self.assertEqual(raised.exception.why, "the answer changed")


if __name__ == "__main__":
    unittest.main()
