"""The network pause's parts at the top (bin/netpause/ holds the pause itself): the watcher's start while paused
(bin/pausedstart.py), a review the drop cut off (bin/netpasses.py through bin/pausepass.py), a review's time limit, no
review start while paused (bin/background.py), Claude down at a review start, and the chip. The health check and
Claude's login check are health's own tests (bin/health/tests/). In one process, the probes mocked: seconds. The
watcher end to end: tests/test_watcher.py."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
from core import paneinput  # noqa: E402
import background  # noqa: E402
from health import login, probe  # noqa: E402
import netpasses  # noqa: E402
import pausedstart  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
import server  # noqa: E402
from kit import clocks  # noqa: E402
from netpause import api as netpause, pause  # noqa: E402
from reviews import jobfiles, queue, ready, startsoon, startstep  # noqa: E402

AT = "2026-10-06T10:00:00Z"
NAME = "pr-watch-api-215"
CUT = "⏺ Reading the diff\n  ⎿  API Error: Connection error.\n\n❯ \n"          # Claude Code gave up: no network
RETRYING = "⏺ Reading the diff\n  ⎿  API Error (Connection error.) · Retrying in 4 seconds… (attempt 2/10)\n"


def at(minutes=0):
    return prwatch.parse_stamp(AT) + timedelta(minutes=minutes)


def stamp(minutes=0):
    return at(minutes).strftime(prwatch.STAMP)


class Top(unittest.TestCase):

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="netpause-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.state = os.path.join(folder, "state")
        os.makedirs(self.state)
        self.config = {"state_dir": self.state, "check_interval": 60,
                       "repos": [{"name": "api", "host": "github.com"}, {"name": "web", "host": "ghe.example.com"}],
                       "auto_review": {"enabled": True, "background": True}}

    def paused(self, what="GitHub", minutes=0):
        pause.begin(self.state, what, f"offline:{what}", stamp(minutes))

    def record(self):
        return {"name": NAME, "repo": "api", "pr": 215, "session": "s-215", "startedAt": AT, "limit": 30}

    def status(self, text=None):
        """The pass's status file (line 2: its lock's "Waiting for:"); written first when `text` is given."""
        path = background.home(self.config, NAME, "status")
        if text is not None:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w") as out:
                out.write(text)
        with open(path) as source:
            return source.read()

    # ---------- the health check ----------

    def test_while_paused_a_start_only_asks_every_30_s_and_green_checks_at_once(self):
        self.assertFalse(pausedstart.still_paused(self.config, at()), "not paused: the start goes on as usual")
        self.paused()
        with mock.patch.object(pausedstart.health, "failing", return_value=["GitHub"]) as asked, \
                mock.patch.object(prwatch, "ask_check") as check:
            self.assertTrue(pausedstart.still_paused(self.config, at() + timedelta(seconds=10)))
            asked.assert_not_called()
            self.assertTrue(pausedstart.still_paused(self.config, at() + timedelta(seconds=30)), "red: it stays")
            asked.assert_called_once_with(prwatch.HOST, self.config, ["GitHub"])   # the app's host, what it waits for
            check.assert_not_called()
            asked.return_value = []
            self.assertFalse(pausedstart.still_paused(self.config, at() + timedelta(seconds=60)))
            check.assert_called_once_with(self.config)
        self.assertFalse(netpause.on(self.state), "green: the pause ended")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("went on: GitHub answered again", log.read())

    def test_check_now_while_paused_asks_at_once_and_red_answers_it(self):
        self.paused()
        pressed = os.path.join(self.state, prwatch.CHECK_NOW_FILE)
        open(pressed, "w").close()
        with mock.patch.object(pausedstart.health, "failing", return_value=["GitHub"]) as asked:
            self.assertTrue(pausedstart.still_paused(self.config, at() + timedelta(seconds=5)))
        self.assertEqual(asked.call_count, 1, "not 30 s later: at once")
        self.assertFalse(os.path.exists(pressed), "answered: still no network")

    # ---------- the review passes ----------

    def test_a_review_the_drop_cut_off_keeps_its_lock_frees_its_worker_and_its_turn_comes_after_the_pause(self):
        record = self.record()
        self.status("reviewing: step 3/6\nreading the diff\n")
        with mock.patch.object(netpasses, "screen", return_value=CUT):
            self.assertIsNone(pausepass.turn(self.config, NAME, record, at()), "not paused: as usual")
            self.paused()
            said = pausepass.turn(self.config, NAME, record, at(1))
        self.assertTrue(pausepass.landed(said), said)
        self.assertEqual((record["paused"], record["pausedBy"]), (stamp(1), "the network drop"))
        self.assertEqual(self.status(), "reviewing: step 3/6\npaused: no network\n", "nothing merges half-reviewed")
        self.assertIsNone(pausepass.ends_at(record, self.config), "no time limit while it waits")
        self.assertEqual(pausepass.turn(self.config, NAME, record, at(5)), [], "it waits, its lock kept")
        self.assertEqual(pausepass.due(self.config, {NAME: record}), [], "its turn waits for the pause's end")
        pause.end(self.state, stamp(10))
        pausepass.turn(self.config, NAME, record, at(10))
        self.assertEqual(pausepass.due(self.config, {NAME: record}), [(NAME, record)], "first in its queue")
        self.assertEqual(record["netResumed"], stamp(10))

    def test_green_lets_the_reviews_it_paused_go_on_at_once_also_in_manual(self):
        """In Manual, or after hours, no check comes after green to run the start step: the health check does it."""
        record = self.record()
        self.status("reviewing: step 3/6\nreading the diff\n")
        self.paused()
        with mock.patch.object(netpasses, "screen", return_value=CUT):
            pausepass.turn(self.config, NAME, record, at(1))
        path = background.home(self.config, "sessions.json")
        prwatch.write_json(path, {NAME: record})
        manual = dict(self.config, check_interval=0)
        with mock.patch.object(pausedstart.health, "failing", return_value=[]), \
                mock.patch.object(prwatch, "ask_check", return_value=False), \
                mock.patch.object(background, "listing", return_value={"queue": {}}), \
                mock.patch.object(background, "tell") as told, \
                mock.patch.object(paneinput, "type_into", return_value=paneinput.SENT) as typed, \
                mock.patch.object(pausepass.health, "transcript", return_value=None):
            self.assertFalse(pausedstart.still_paused(manual, at(2)))
        typed.assert_called_once_with(NAME, "continue", None, None)
        self.assertIn("goes on after its pause", told.call_args[0][1][0][0])
        self.assertNotIn("paused", background.load(path, {})[NAME])
        self.assertEqual(self.status(), "reviewing: step 3/6\nreading the diff\n")

    def test_a_review_claude_code_gives_up_on_just_after_the_pause_goes_on_once(self):
        record = self.record()
        self.status("reviewing: step 3/6\nreading the diff\n")
        self.paused()
        pause.end(self.state, stamp(4))
        with mock.patch.object(netpasses, "screen", return_value=CUT):
            said = pausepass.turn(self.config, NAME, record, at(5))
            self.assertTrue(pausepass.landed(said), "missed while paused: its turn comes at once")
            self.assertEqual(pausepass.due(self.config, {NAME: record}), [(NAME, record)])
            for key in ("paused", "pausedBy", "resume", "uncountedAt"):   # go_on_next() typed "continue"
                record.pop(key)
            self.assertIsNone(pausepass.turn(self.config, NAME, record, at(6)), "once per pause: its old line stays")
            self.assertIsNone(pausepass.turn(self.config, NAME, dict(self.record(), startedAt=stamp(5)), at(6)),
                              "a pass started after the pause has no drop to go on from")
            self.assertIsNone(pausepass.turn(self.config, NAME, self.record(), at(10)), "5 min after its end: as usual")

    def test_a_review_claude_code_still_retries_is_not_cut_off(self):
        self.paused()
        for screen in (RETRYING, "⏺ Bash(gh pr diff 215)\n  ⎿  +def connection_error(): pass\n", ""):
            with self.subTest(screen=screen), mock.patch.object(netpasses, "screen", return_value=screen):
                record = self.record()
                self.assertIsNone(pausepass.turn(self.config, NAME, record, at()))
                self.assertNotIn("paused", record)
        with mock.patch.object(netpasses, "screen", return_value=CUT):
            self.assertIsNotNone(pausepass.turn(self.config, NAME, self.record(), at()), "the same pass, cut off")

    def test_its_pause_is_counted_once_when_it_goes_on(self):
        """Paused from 10:05 (the drop) to 10:20, cut off at 10:06, going on at 10:21: 16 min left out, not 31."""
        self.status("reviewing: step 3/6\nreading the diff\n")
        with clocks(AT, 1000):
            record = dict(self.record(), **netpause.counted_from(self.state))
        with clocks(stamp(5), 1300):
            self.paused(minutes=5)
        with clocks(stamp(6), 1360), mock.patch.object(netpasses, "screen", return_value=CUT):
            pausepass.turn(self.config, NAME, record, at(6))
        with clocks(stamp(20), 2200):
            pause.end(self.state, stamp(20))
            pausepass.turn(self.config, NAME, record, at(20))
        prwatch.write_json(background.home(self.config, "sessions.json"), {NAME: record})
        with clocks(stamp(21), 2260), mock.patch.object(background, "listing", return_value={"queue": {}}), \
                mock.patch.object(paneinput, "type_into", return_value=paneinput.SENT) as typed, \
                mock.patch.object(pausepass.health, "transcript", return_value=None):
            said = pausepass.go_on_next(self.config, set(), at(21))
            record = background.load(background.home(self.config, "sessions.json"), {})[NAME]
            self.assertEqual(pausepass.ends_at(record, self.config), at(46), "its 30 min, and the 16 it waited")
        typed.assert_called_once_with(NAME, "continue", None, None)
        self.assertIn("goes on after its pause", said[0][0])
        self.assertEqual(record["pausedFor"], 60, "only the minute after the pause's end: the rest was not counted")
        self.assertEqual(self.status(), "reviewing: step 3/6\nreading the diff\n", "its status line as before")

    def test_a_review_whose_mac_slept_2_h_is_not_stopped_at_wake(self):
        """The maintainer: "what if mac goes to sleep". 2 h 10 min on the wall, 10 awake minutes: 20 left of 30."""
        with clocks(AT, 1000):
            record = dict(self.record(), **netpause.counted_from(self.state))
        with clocks("2026-10-06T12:10:00Z", 1600):
            self.assertEqual(pausepass.ends_at(record, self.config), prwatch.parse_stamp("2026-10-06T12:30:00Z"))
            self.assertEqual(pausepass.after(record, background.ASK_MINUTES, self.config),
                             at(background.ASK_MINUTES + 120), "its question time counts awake time too")

    # ---------- the starts and the chip ----------

    def test_no_review_starts_while_paused(self):
        with mock.patch.object(ready, "lacking"), mock.patch.object(queue, "settle_waits", return_value=[]), \
                mock.patch.object(background, "settle_reopened", return_value=[]), \
                mock.patch.object(jobfiles, "prune"), mock.patch.object(startsoon, "stepped"), \
                mock.patch.object(background.prwatch, "reread", side_effect=lambda config, *repo: config), \
                mock.patch.object(startstep, "start_next", return_value=[("api PR 215: started", None)]) as start:
            self.paused()
            self.assertEqual(background.tick(self.config, {}, now=at()), [])
            start.assert_not_called()
            pause.end(self.state, stamp(1))
            self.assertEqual(background.tick(self.config, {}, now=at(1)), [("api PR 215: started", None)])

    def test_claude_down_at_a_review_start_pauses_through_the_apps_host(self):
        """A review start hands health the app's host, whose network pause and errors file the pause: one record,
        and the start's own failure is kept out."""
        with mock.patch.object(login, "check", return_value=(False, login.LOGGED_OUT)), \
                mock.patch.object(probe, "claude_answers", return_value=False), \
                self.assertRaises(RuntimeError) as said:
            background.start(self.config, self.config["repos"][0], {"pr": 215}, self.state, at())
        self.assertEqual(str(said.exception), probe.CLAUDE_UNREACHABLE)
        self.assertEqual(netpause.current(self.state)["waitingFor"], ["Claude"])
        self.assertIsNone(prwatch.report("background reviews", "error", "Background reviews not started: "
                                         + probe.CLAUDE_UNREACHABLE, state_dir=self.state), "the pause stands for it")
        self.assertEqual(prwatch.read_errors(self.state), [], "a drop under a minute shows nothing")
        since = prwatch.parse_stamp(netpause.current(self.state)["since"])
        with mock.patch.object(pausedstart.health, "failing", return_value=["Claude"]):
            self.assertTrue(pausedstart.still_paused(self.config, since + timedelta(seconds=70)))
        self.assertEqual([record["message"] for record in prwatch.read_errors(self.state)],
                         ["Can't reach Claude from this Mac · check the VPN or the network"],
                         "the health check once it is a minute old")

    def test_a_drop_under_a_minute_shows_no_line_banner_or_cover(self):
        """The maintainer, 2026-10-15: "AGAIN I just got my laptop out of the backpack". The page's state at 40 s:
        the chip as before the drop, no repo failing (the banner, the cover); at 70 s the pause since its start."""
        watcher = {"installed": True, "running": True, "interval": 60, "secondsAgo": 40}
        cards = [{"name": "api", "prs": [], "fetchedAt": AT, "asOf": AT, "error": "paused: no network",
                  "errorKind": "offline", "stale": True, "failedAt": AT}]
        health = {"finishedAt": AT, "lastGoodAt": AT, "repos": {"api": {"ok": False, "kind": "offline",
                                                                         "error": "dial tcp: i/o timeout"}}}
        self.paused()
        repos, seen = netpause.page(self.state, at() + timedelta(seconds=40), cards, health)
        chip = server.health_of(watcher, seen, now=at() + timedelta(seconds=40))
        self.assertEqual((chip["level"], chip["kind"]), ("green", "ok"), chip)
        self.assertEqual([repo.get("error") for repo in repos], [None], "no banner, no cover")
        self.assertFalse(server.netpause_api.shown(self.state, at() + timedelta(seconds=40)), "the menu bar's icon")
        repos, seen = netpause.page(self.state, at() + timedelta(seconds=70), cards, health)
        chip = server.health_of(watcher, seen, now=at() + timedelta(seconds=70))
        self.assertEqual((chip["kind"], chip["since"]), ("offline", AT))
        self.assertTrue(chip["text"].startswith("Paused · can't reach GitHub since"), chip)
        self.assertEqual([repo["error"] for repo in repos], ["paused: no network"])

    def test_the_chip_says_paused_never_an_error(self):
        watcher = {"installed": True, "running": True, "interval": 60, "secondsAgo": 900}
        health = {"repos": {"api": {"ok": False, "kind": "offline", "error": "timed out"}},
                  "paused": {"since": AT, "waitingFor": ["GitHub"]}}
        chip = server.health_of(watcher, health, now=at(15))
        self.assertEqual((chip["level"], chip["kind"], chip["text"]),
                         ("amber", "offline", f"Paused · can't reach GitHub since {prwatch.when(AT, at(15))}"),
                         "never Stopped: no check starts while paused")
        self.assertEqual(server.health_of(dict(watcher, off={"since": AT}), health)["text"], "Off",
                         "shut down is said first")
        self.assertEqual(json.loads(json.dumps(chip))["since"], AT)


if __name__ == "__main__":
    unittest.main()
