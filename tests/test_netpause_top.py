"""The network pause's parts at the top (bin/netpause/ holds the pause itself): the health check and the watcher's start
while paused (bin/healthcheck.py), Claude's login check that is the network (bin/claudelogin.py), a review the drop cut
off (bin/netpasses.py through bin/pausepass.py), a review's time limit, no review start while paused
(bin/background.py), and the chip. In one process, the probes mocked: seconds. The watcher end to end:
tests/test_watcher.py."""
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
import background  # noqa: E402
import claudelogin  # noqa: E402
import healthcheck  # noqa: E402
import netpasses  # noqa: E402
import paneinput  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
import server  # noqa: E402
from kit import clocks  # noqa: E402
from netpause import api as netpause, pause  # noqa: E402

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

    def test_green_needs_every_host_and_claudes_servers_while_the_pause_waits_for_them(self):
        answers = {"github.com": "octo", "ghe.example.com": RuntimeError("gh api user: error connecting to ghe.example.com")}

        def login(host, timeout):
            if isinstance(answers[host], Exception):
                raise answers[host]
            return answers[host]
        with mock.patch.object(prwatch, "gh_login", login), \
                mock.patch.object(healthcheck, "claude_answers", return_value=False) as claude:
            self.assertEqual(healthcheck.failing(self.config), ["GitHub"], "a pause for GitHub asks GitHub")
            claude.assert_not_called()
            self.assertEqual(healthcheck.failing(self.config, ["GitHub", "Claude"]), ["GitHub", "Claude"])
            answers["ghe.example.com"] = RuntimeError("To get started with GitHub CLI, please run:  gh auth login")
            self.assertEqual(healthcheck.failing(self.config, ["GitHub"]), [], "a logged-out gh is an answer")

    def test_while_paused_a_start_only_asks_every_30_s_and_green_checks_at_once(self):
        self.assertFalse(healthcheck.still_paused(self.config, at()), "not paused: the start goes on as usual")
        self.paused()
        with mock.patch.object(healthcheck, "failing", return_value=["GitHub"]) as asked, \
                mock.patch.object(prwatch, "ask_check") as check:
            self.assertTrue(healthcheck.still_paused(self.config, at() + timedelta(seconds=10)))
            asked.assert_not_called()
            self.assertTrue(healthcheck.still_paused(self.config, at() + timedelta(seconds=30)), "red: it stays")
            self.assertEqual(asked.call_count, 1)
            check.assert_not_called()
            asked.return_value = []
            self.assertFalse(healthcheck.still_paused(self.config, at() + timedelta(seconds=60)))
            check.assert_called_once_with(self.config)
        self.assertFalse(netpause.on(self.state), "green: the pause ended")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("went on: GitHub answered again", log.read())

    def test_check_now_while_paused_asks_at_once_and_red_answers_it(self):
        self.paused()
        pressed = os.path.join(self.state, prwatch.CHECK_NOW_FILE)
        open(pressed, "w").close()
        with mock.patch.object(healthcheck, "failing", return_value=["GitHub"]) as asked:
            self.assertTrue(healthcheck.still_paused(self.config, at() + timedelta(seconds=5)))
        self.assertEqual(asked.call_count, 1, "not 30 s later: at once")
        self.assertFalse(os.path.exists(pressed), "answered: still no network")

    def test_claude_logged_out_while_its_servers_do_not_answer_is_the_pause(self):
        out = (False, claudelogin.LOGGED_OUT)
        with mock.patch.object(claudelogin, "check", return_value=out), \
                mock.patch.object(healthcheck, "claude_answers", return_value=True):
            self.assertEqual(claudelogin.ready(self.config, "claude", at()), out)
        self.assertFalse(netpause.on(self.state), "its servers answer: a real logout, said as before")
        with mock.patch.object(claudelogin, "check", return_value=out), \
                mock.patch.object(healthcheck, "claude_answers", return_value=False):
            self.assertEqual(claudelogin.ready(self.config, "claude", at()), (False, healthcheck.CLAUDE_UNREACHABLE))
        self.assertEqual(netpause.current(self.state)["waitingFor"], ["Claude"])
        self.assertIsNone(prwatch.report("background reviews", "error", "Background reviews not started: "
                                         + healthcheck.CLAUDE_UNREACHABLE, state_dir=self.state),
                          "the pause stands for it")
        self.assertEqual([record["message"] for record in prwatch.read_errors(self.state)],
                         ["Can't reach Claude from this Mac · check the VPN or the network"])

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
        with mock.patch.object(healthcheck, "failing", return_value=[]), \
                mock.patch.object(prwatch, "ask_check", return_value=False), \
                mock.patch.object(background, "listing", return_value={"queue": {}}), \
                mock.patch.object(background, "tell") as told, \
                mock.patch.object(paneinput, "type_into", return_value=paneinput.SENT) as typed, \
                mock.patch.object(pausepass.presence, "transcript", return_value=None):
            self.assertFalse(healthcheck.still_paused(manual, at(2)))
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
                mock.patch.object(pausepass.presence, "transcript", return_value=None):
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
        with mock.patch.object(background, "lacking"), mock.patch.object(background, "settle_waits", return_value=[]), \
                mock.patch.object(background, "settle_reopened", return_value=[]), \
                mock.patch.object(background.jobfiles, "prune"), mock.patch.object(background.startsoon, "stepped"), \
                mock.patch.object(background.prwatch, "reread", side_effect=lambda config, *repo: config), \
                mock.patch.object(background, "start_next", return_value=[("api PR 215: started", None)]) as start:
            self.paused()
            self.assertEqual(background.tick(self.config, {}, now=at()), [])
            start.assert_not_called()
            pause.end(self.state, stamp(1))
            self.assertEqual(background.tick(self.config, {}, now=at(1)), [("api PR 215: started", None)])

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
