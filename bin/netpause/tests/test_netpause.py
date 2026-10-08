"""The network pause on the test kit (tests/kit.py): what it keeps out, its one record per place and pause, the end
that closes what the drop left, the one line, and a review's counted time (awake, unpaused). Seconds: no install, no
watcher. The top's parts (the health check, the passes, the watcher) are in tests/test_netpause_top.py."""
import os
import sys
import unittest
from datetime import timedelta
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import clock  # noqa: E402
from errors import api as errors_api  # noqa: E402
from netpause import api  # noqa: E402
from kit import AT, Kit, clocks  # noqa: E402

TIMEOUT = 'Get "https://api.github.com/repos/acme/api": dial tcp 10.0.0.1:443: i/o timeout'
CANT = "Can't reach github.com from this Mac · check the VPN or the network"
LOCK = "web PR 208: reviewing lock not dismissed: error connecting to api.github.com"


class NetPause(unittest.TestCase):

    def kit(self):
        kit = Kit().plug(errors_api, api)
        self.addCleanup(kit.close)
        return kit

    def offline(self, kit, place="api", host="github.com"):
        """What prwatch.network_failure reports for a step that cannot reach `host`."""
        return kit.report(api.NETWORK, "info", CANT.replace("github.com", host), detail=f"{place}: {TIMEOUT}",
                          fix_hint=api.HINT, repo=place, recovers=True, group=f"offline:{host}")

    def records(self, kit):
        return errors_api.read_errors(kit.state_dir)

    def test_it_hooks_only_the_held_point(self):
        kit = Kit().plug(api)
        self.addCleanup(kit.close)
        self.assertEqual({point: len(hooks) for point, hooks in kit.hooks.items() if hooks},
                         {"errors": 1, "errors.held": 1}, "errors: the kit's own")

    def test_the_first_failure_that_cannot_reach_github_pauses_and_is_its_one_record(self):
        """The maintainer: "if connection disappears assume it's paused, to avoid a multitude of errors"."""
        kit = self.kit()
        self.assertIsNotNone(self.offline(kit))
        for place in ("web", "docs", "update check"):
            self.assertIsNone(self.offline(kit, place), "the pause stands for it")
        self.assertEqual(api.current(kit.state_dir), {"since": AT, "waitingFor": ["GitHub"]})
        [record] = self.records(kit)
        self.assertEqual((record["severity"], record["count"], record["message"]), ("info", 1, CANT + " (api)"))
        self.assertEqual(kit.messages, [], "no notification")
        self.assertEqual(len(kit.lines), 1)
        self.assertTrue(kit.lines[0].startswith("paused: can't reach GitHub;"), kit.lines)

    def test_the_update_checks_failure_alone_pauses_nothing(self):
        """The releases' host need not be a repo's: one it cannot reach must not stop the PR checks."""
        kit = self.kit()
        self.assertIsNotNone(self.offline(kit, "update check"))
        self.assertFalse(api.on(kit.state_dir))

    def test_while_paused_a_failure_that_means_the_network_is_not_written(self):
        kit = self.kit()
        self.offline(kit)
        for message in ("api login failed: cannot tell who gh is logged in as on github.com: timed out",
                        "web block failed: invalid character '<' looking for beginning of value",
                        "Background reviews not started: Claude Code is not logged in (claude auth login)",
                        LOCK, "api PR 215: the review's lock is not refreshed: GitHub did not answer",
                        "api: auto-rebase failed: gh pr list: timed out after 60 s"):
            self.assertIsNone(kit.report("watcher", "error", message), message)
        self.assertIsNotNone(kit.report("watcher", "error", "web watch failed: gh: Not Found (HTTP 404)"),
                             "a real error with the network up shows as today")
        self.assertIsNotNone(kit.report("watcher", "error", "web block failed: GraphQL: Something went wrong",
                                        detail="Traceback: ... ConnectionResetError"), "its message decides")
        self.assertEqual(len(self.records(kit)), 3)

    def test_with_the_network_up_nothing_is_kept_out(self):
        kit = self.kit()
        for message in ("web watch failed: gh: Not Found (HTTP 404)", "web block failed: gh: timed out after 60 s",
                        "Background reviews not started: Claude Code is not logged in (claude auth login)"):
            self.assertIsNotNone(kit.report("watcher", "error", message), message)
        self.assertFalse(api.on(kit.state_dir), "only an unreachable place pauses, not any timeout")

    def test_what_means_the_network(self):
        self.assertTrue(api.offline("gh api repos/acme/web: invalid character '<' looking for beginning of value"),
                        "an HTML page where JSON was due: a VPN's or a captive portal's")
        self.assertTrue(api.offline("Background reviews not started: Claude Code is not logged in"))
        self.assertFalse(api.offline("gh: Not Found (HTTP 404)"))
        self.assertFalse(api.offline("GraphQL: Could not resolve to a Repository with the name 'acme/web'"))
        self.assertTrue(api.cut_off("⏺ Reading the diff\n  ⎿  API Error: Connection error.\n\n❯ \n"))
        self.assertTrue(api.cut_off("  ⎿  Unable to connect to API due to poor internet connection\n"))
        for screen in ("  ⎿  API Error (Connection error.) · Retrying in 4 seconds… (attempt 2/10)\n",
                       "⏺ Bash(curl api)\n  ⎿  curl: (6) fetch failed: connection error\n",
                       "⏺ The gh call failed with an API error: connection error. Trying the REST route.\n", ""):
            with self.subTest(screen=screen):
                self.assertFalse(api.cut_off(screen), "Claude Code still tries, or a tool's own output")

    def test_each_place_is_one_record_and_the_line_names_what_it_waits_for(self):
        kit = self.kit()
        self.offline(kit)
        self.offline(kit, host="ghe.example.com")
        api.pause_for_claude(kit, kit.state_dir, "Claude Code is not logged in (claude auth login)")
        api.pause_for_claude(kit, kit.state_dir, "Claude Code is not logged in (claude auth login)")
        paused = api.current(kit.state_dir)
        self.assertEqual(paused["waitingFor"], ["GitHub", "Claude"])
        self.assertEqual(sorted(record["message"].split(" from ")[0] for record in self.records(kit)),
                         ["Can't reach Claude", "Can't reach ghe.example.com", "Can't reach github.com"])
        self.assertEqual(api.text(paused, kit.clock()),
                         f"Paused · can't reach GitHub and Claude since {clock.when(AT, kit.clock())}")
        chip = api.chip(paused, kit.clock())
        self.assertEqual((chip["level"], chip["kind"], chip["since"]), ("amber", "offline", AT))
        self.assertIn("goes on by itself once GitHub and Claude answer again", chip["detail"])
        self.assertEqual(api.text({"since": AT, "waitingFor": ["Claude"]}, kit.clock()),
                         f"Paused · can't reach Claude since {clock.when(AT, kit.clock())}")

    def test_green_ends_the_pause_and_closes_what_the_drop_left(self):
        """The maintainer: "resumed automatically if healthcheck is green"; the errors from the drop close themselves."""
        kit = self.kit()
        old = "web: auto-rebase failed: gh pr list: timed out after 60 s"
        kit.report("watcher", "warning", old)                # an hour before the drop: not its
        kit.clock.move(hours=1)
        kit.report("review passes", "error", LOCK)          # just before the pause began: the drop's
        kit.report("watcher", "error", "web watch failed: gh: Not Found (HTTP 404)")
        self.offline(kit)
        kit.clock.move(minutes=5)
        self.assertIsNone(api.tried(kit, kit.state_dir, ["GitHub"]))
        self.assertTrue(api.on(kit.state_dir), "red: it stays paused")
        kit.clock.move(minutes=5)
        was = api.tried(kit, kit.state_dir, [])
        self.assertEqual(was["since"], "2026-10-06T11:00:00Z")
        self.assertFalse(api.on(kit.state_dir))
        closed = {record["message"]: record["recoveredAt"] for record in self.records(kit)}
        self.assertEqual(closed, {old: None, LOCK: "2026-10-06T11:10:00Z", CANT + " (api)": "2026-10-06T11:10:00Z",
                                  "web watch failed: gh: Not Found (HTTP 404)": None}, "a real error stays open")
        self.assertTrue(kit.lines[-1].startswith("went on: GitHub answered again"), kit.lines)
        self.assertEqual(api.ended(kit.state_dir), "2026-10-06T11:10:00Z")
        self.assertIsNotNone(self.offline(kit, "web"), "a new pause: its own record again")
        self.assertIsNone(api.ended(kit.state_dir), "paused again")
        self.assertIsNotNone(api.end(kit, kit.state_dir))
        self.assertIsNone(api.end(kit, kit.state_dir), "nothing to end twice")

    def test_the_health_check_is_due_every_30_s_while_paused(self):
        kit = self.kit()
        now = kit.clock()
        self.assertFalse(api.due(kit.state_dir, now + timedelta(hours=1)), "not paused: none")
        self.offline(kit)
        self.assertFalse(api.due(kit.state_dir, now + timedelta(seconds=29)), "the failure was its first try")
        self.assertTrue(api.due(kit.state_dir, now + timedelta(seconds=30)))
        api.tried(kit, kit.state_dir, ["GitHub"], at="2026-10-06T10:00:30Z")
        self.assertFalse(api.due(kit.state_dir, now + timedelta(seconds=45)))
        self.assertTrue(api.due(kit.state_dir, now + timedelta(seconds=60)))

    def test_a_review_counts_only_awake_unpaused_time(self):
        """The maintainer: "what if mac goes to sleep". The lid closed 2 h mid-pass, then 5 awake min paused."""
        kit = self.kit()
        with clocks("2026-10-06T10:00:00Z", 1000):
            record = dict(startedAt="2026-10-06T10:00:00Z", **api.counted_from(kit.state_dir))
        with clocks("2026-10-06T12:10:00Z", 1600):     # 2 h 10 min on the wall, 10 min awake
            self.assertEqual(api.uncounted(record, kit.state_dir), 7200)
            self.offline(kit)
        with clocks("2026-10-06T12:15:00Z", 1900):
            self.assertEqual(api.uncounted(record, kit.state_dir), 7200 + 300, "the pause going on")
            api.end(kit, kit.state_dir)
        with clocks("2026-10-06T12:20:00Z", 2200):
            self.assertEqual(api.uncounted(record, kit.state_dir), 7200 + 300, "kept after its end")
        self.assertEqual(api.uncounted({"startedAt": "2026-10-06T10:00:00Z"}, kit.state_dir), 0,
                         "a pass started before this version: the wall clock, as before")

    def test_the_tests_mac_never_sleeps_unless_a_test_says_so(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-06T10:00:00Z"}):
            os.environ.pop("PR_WATCH_AWAKE", None)
            self.assertEqual(clock.slept(), 0)


if __name__ == "__main__":
    unittest.main()
