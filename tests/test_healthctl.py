"""pr-watch-ctl.sh health (bin/healthctl.py): "PR Watch: green" and exit 0, or one line per problem and exit 1, the
text and --json the same; the dashboard's /api/health carries the same verdict; each source of facts (health.json,
errors.log, the rogue look, the sessions' own lines, the move log) reaches its rule. A sandbox HOME; the health
check's lines are made up (nothing reaches launchctl or gh). Seconds."""
import atexit
import io
import json
import os
import runpy
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
sys.path.insert(0, TESTS)
HOME = tempfile.mkdtemp(prefix="pr-watch-healthctl-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
os.environ["PR_WATCH_NOW"] = "2026-10-28T22:00:00Z"

import healthctl  # noqa: E402
import prwatch  # noqa: E402
import server  # noqa: E402
from errors import api as errors  # noqa: E402
from reviews import api as reviews  # noqa: E402

GREEN = [{"id": "watcher", "name": "Watcher", "level": "green", "text": "running", "fix": None, "problem": None}]
OFF = {"id": "login:github.com", "name": "gh on github.com", "level": "red", "text": "not logged in: no token",
       "fix": None, "problem": None}
LATE = "2026-10-28T18:00:00Z pr orders#167: Held → Fixing by app v3"      # Fixing may stay 70 min


def put(*parts, data):
    path = os.path.join(HOME, *parts)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as out:
        out.write(data if isinstance(data, str) else json.dumps(data))


def error(**fields):
    return dict({"id": "e1", "key": "my PRs|push", "source": "my PRs", "severity": "error", "message": "push failed",
                 "firstSeen": "2026-10-28T20:00:00Z", "lastSeen": "2026-10-28T21:50:00Z", "count": 3}, **fields)


class Healthctl(unittest.TestCase):

    def setUp(self):
        self.addCleanup(self.empty)
        put("config.json", data={"me": "octo", "repos": [{"repo": "acme/api"}]})
        self.config = prwatch.load()

    @staticmethod
    def empty():
        """The sandbox home, as a test starts: the config file alone."""
        for name in os.listdir(HOME):
            path = os.path.join(HOME, name)
            shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)

    def say(self, *words, lines=GREEN):
        """(exit code, what main() printed) with the health check's lines made up."""
        out = io.StringIO()
        with mock.patch.object(healthctl.setup, "health", return_value=lines), \
                mock.patch.object(healthctl.setup, "health_report") as report, redirect_stdout(out):
            code = healthctl.main(list(words))
        report.assert_called_once_with(lines, self.config["state_dir"])
        return code, out.getvalue()

    def test_all_fine_is_green_and_exits_0(self):
        self.assertEqual(self.say(), (0, "PR Watch: green\n"))
        code, said = self.say("--json")
        self.assertEqual((code, json.loads(said)), (0, {"green": True, "problems": [], "at": "2026-10-28T22:00:00Z"}))

    def test_problems_are_one_line_each_exit_1_and_the_json_agrees(self):
        put("health.json", data={"failing": {"api watch": {"error": "HTTP 502", "since": "2026-10-28T20:10:00Z"}}})
        put("session-now.json", data={"orders#167": {"doing": "fixing", "waits": "PR Watch's word that replies are posted",
                                                     "on": "PR Watch", "at": "2026-10-28T21:10:00Z", "session": "abc"}})
        put(".claude", "sessions", "1.json", data={"pid": os.getpid(), "sessionId": "abc", "name": "orders#167"})
        code, text = self.say(lines=GREEN + [OFF])
        wanted = ["gh on github.com: not logged in: no token · you · login",
                  "api watch failing since 20:10 UTC: HTTP 502 · app · step",
                  "session orders#167 waits for PR Watch since 21:10 UTC: PR Watch's word that replies are posted · app · waits"]
        self.assertEqual((code, text.splitlines()), (1, wanted))
        code, said = self.say("--json", lines=GREEN + [OFF])
        found = json.loads(said)
        self.assertEqual((code, found["green"], [one["line"] for one in found["problems"]]), (1, False, wanted))
        self.assertEqual([one["rule"] for one in found["problems"]], ["login", "step", "waits"])

    def test_a_config_that_does_not_parse_gives_only_its_own_line(self):
        put("config.json", data="{ not json")
        line = dict(OFF, id="config", name="Config", text="config.json does not parse")
        out = io.StringIO()
        with mock.patch.object(healthctl.setup, "config_line", return_value=line), \
                mock.patch.object(healthctl.setup, "health") as health, redirect_stdout(out):
            code = healthctl.main([])
        self.assertEqual((code, out.getvalue()), (1, "Config: config.json does not parse · app · config\n"))
        health.assert_not_called()

    def test_an_old_error_and_a_rogue_session_name_their_times(self):
        group = "background reviews|group|rogue sessions"
        errors.records.write_errors(self.config["state_dir"], [
            error(), error(id="e2", key=group, source="background reviews", message="1 rogue session",
                           firstSeen="2026-10-28T12:55:00Z", lastSeen="2026-10-28T21:55:00Z")])
        counted = "tmux plan-ABC-5127-api (no record holds it)"
        put("background", "rogue.json", data={"at": "2026-10-28T21:58:00Z", "count": 1, "shown": [counted],
                                              "seen": [counted, "tmux just-started (no record holds it)"]})
        found = healthctl.app_problems(self.config, prwatch.clock())
        self.assertEqual([one["line"] for one in found], [
            "error since 20:00 UTC: push failed · app · error",
            "rogue session since 12:55 UTC: tmux plan-ABC-5127-api (no record holds it) · app · rogue"])

    def test_a_rogue_look_without_an_error_record_counts_from_the_look(self):
        put("background", "rogue.json", data={"at": "2026-10-28T21:58:00Z", "count": 1, "shown": ["process 9 (x)"],
                                              "seen": ["process 9 (x)"]})
        self.assertEqual([one["since"] for one in healthctl.app_problems(self.config, prwatch.clock())],
                         ["2026-10-28T21:58:00Z"])

    def test_the_move_log_reaches_the_flow_rules_and_only_its_tail_is_read(self):
        put("state-machine.log", data="2026-10-28T10:00:00Z pr old#1: Held → Fixing by app v1\n" + LATE + "\n")
        late = lambda: [one["line"] for one in healthctl.flow_problems(self.config, prwatch.clock()) if one["rule"] == "late"]
        self.assertEqual(late(), ["pr old#1 in Fixing since 10:00 UTC: 12 h, limit 70 min, owner your session first · app · late",
                                  "pr orders#167 in Fixing since 18:00 UTC: 4 h, limit 70 min, owner your session first · app · late"])
        with mock.patch.object(healthctl, "LOG_BYTES", len(LATE) + 10):
            self.assertEqual(late(), ["pr orders#167 in Fixing since 18:00 UTC: 4 h, limit 70 min, owner your session first · app · late"],
                             "the first, cut line is left out")

    def test_no_log_gives_no_moves(self):
        self.assertEqual(healthctl.log_lines(os.path.join(HOME, "nothing.log")), [])
        self.assertEqual(healthctl.flow_problems(self.config, prwatch.clock()), [])

    def test_a_rule_that_cannot_look_is_a_problem_never_green(self):
        with mock.patch.object(healthctl, "app_problems", side_effect=RuntimeError("boom")):
            found = healthctl.answer(self.config, GREEN, prwatch.clock())
        self.assertEqual((found["green"], [one["line"] for one in found["problems"]]),
                         (False, ["the self-check could not look: boom · app · selfcheck"]))

    def test_the_script_runs_main_and_exits_with_its_code(self):
        with mock.patch.object(healthctl.setup, "health", return_value=GREEN), \
                mock.patch.object(healthctl.setup, "health_report"), \
                mock.patch.object(sys, "argv", ["healthctl.py", "--json"]), redirect_stdout(io.StringIO()) as out, \
                self.assertRaises(SystemExit) as stopped:
            runpy.run_path(healthctl.__file__, run_name="__main__")
        self.assertEqual((stopped.exception.code, json.loads(out.getvalue())["green"]), (0, True))

    def test_prwatch_health_hands_the_rest_of_its_words_to_main(self):
        with mock.patch.object(healthctl, "main", return_value=1) as main, \
                mock.patch.object(sys, "argv", ["prwatch.py", "health", "--json"]), self.assertRaises(SystemExit) as stopped:
            prwatch.main()
        main.assert_called_once_with(["--json"])
        self.assertEqual(stopped.exception.code, 1)

    def test_the_dashboard_s_answer_carries_the_same_verdict(self):
        put("health.json", data={"failing": {"api watch": {"error": "HTTP 502", "since": "2026-10-28T20:10:00Z"}}})
        with mock.patch.object(server, "config_exists", return_value=True), \
                mock.patch.object(server, "settings_now", return_value=self.config), \
                mock.patch.object(server.background, "revive_timer"), \
                mock.patch.object(server.setup, "health", return_value=GREEN), \
                mock.patch.object(server.setup, "health_report"):
            got = server.health_answer()
        wanted = healthctl.answer(self.config, GREEN, prwatch.clock())
        self.assertEqual((got["checks"], got["green"], got["problems"]), (GREEN, False, wanted["problems"]))
        with mock.patch.object(server, "config_exists", return_value=False):
            self.assertEqual(server.health_answer()["problems"], [])
            self.assertTrue(server.health_answer()["green"])


if __name__ == "__main__":
    unittest.main()
