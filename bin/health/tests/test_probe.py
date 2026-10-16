"""The health check on the test kit (tests/kit.py): GitHub answers on every configured host, Claude's servers only
while the pause waits for them, an answer is enough; and Claude Code's login check that is the network pauses PR
Watch, waiting for Claude (bin/netpause/). Seconds: no install, no watcher, the probes' answers stood in for."""
import os
import sys
import unittest
from datetime import datetime, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api as errors_api  # noqa: E402
from health import api, login, probe  # noqa: E402
from netpause import api as netpause  # noqa: E402
from kit import Kit  # noqa: E402

CONFIG = {"repos": [{"name": "api", "host": "github.com"}, {"name": "web", "host": "ghe.example.com"}]}
NOON = datetime(2026, 10, 6, 12, 0, tzinfo=timezone.utc)
UNREACHED = "gh api user: error connecting to ghe.example.com"
LOGGED_OUT_GH = "To get started with GitHub CLI, please run:  gh auth login"


class Failing(unittest.TestCase):

    def kit(self, answers):
        """A kit whose GitHub answers who is logged in on each host from `answers` ({host: login or failure})."""
        kit = Kit(config=CONFIG)
        self.addCleanup(kit.close)
        self.asked = []

        def login_of(host, *words, timeout=30):
            self.asked.append((host, words, timeout))   # kept, not asserted here: the probe takes any failure
            if isinstance(answers[host], Exception):
                raise answers[host]
            return answers[host]
        kit.github.gh_text = login_of
        return kit

    def test_green_needs_every_host_and_claudes_servers_only_while_the_pause_waits_for_them(self):
        answers = {"github.com": "octo", "ghe.example.com": RuntimeError(UNREACHED)}
        kit = self.kit(answers)
        with mock.patch.object(probe, "claude_answers", return_value=False) as claude:
            self.assertEqual(api.failing(kit, kit.config()), ["GitHub"], "a pause for GitHub asks GitHub")
            claude.assert_not_called()
            self.assertEqual({(words, timeout) for _, words, timeout in self.asked},
                             {(("api", "user", "--jq", ".login"), probe.PROBE_SECONDS)}, "who gh is there, briefly")
            self.assertEqual(api.failing(kit, kit.config(), ["GitHub", "Claude"]), ["GitHub", "Claude"])
            answers["ghe.example.com"] = RuntimeError(LOGGED_OUT_GH)
            self.assertEqual(api.failing(kit, kit.config(), ["GitHub"]), [], "a logged-out gh is an answer")
            answers["ghe.example.com"] = ""
            self.assertEqual(api.failing(kit, kit.config(), ["GitHub"]), [], "no login said is an answer too")

    def test_no_repo_asks_github_com(self):
        kit = Kit(answers={("api", "user"): RuntimeError("dial tcp 10.0.0.1:443: i/o timeout")})
        self.addCleanup(kit.close)
        self.assertEqual(api.failing(kit, kit.config()), ["GitHub"])
        kit = Kit(answers={("api", "user"): "octo"})
        self.addCleanup(kit.close)
        self.assertEqual(api.failing(kit, kit.config()), [])
        self.assertEqual(kit.github.calls, [("github.com", ("api", "user", "--jq", ".login"), None)])


class ClaudeGone(unittest.TestCase):
    """A login check that says no, or does not answer, while Claude's servers do not answer either is the network."""

    def setUp(self):
        self.kit = Kit().plug(errors_api, netpause)
        self.addCleanup(self.kit.close)

    def ready(self, said, servers_answer):
        with mock.patch.object(login, "check", return_value=said), \
                mock.patch.object(probe, "claude_answers", return_value=servers_answer):
            return api.ready(self.kit, self.kit.config(), "claude", NOON)

    def test_logged_out_while_its_servers_answer_is_a_real_logout(self):
        out = (False, login.LOGGED_OUT)
        self.assertEqual(self.ready(out, True), out)
        self.assertFalse(netpause.on(self.kit.state_dir), "said as before, never a pause")
        self.assertEqual(self.kit.reported, [])

    def test_no_answer_while_its_servers_do_not_answer_either_pauses_waiting_for_claude(self):
        self.assertEqual(self.ready((None, "Claude Code did not answer its login check in 30 s"), False),
                         (None, probe.CLAUDE_UNREACHABLE))
        self.assertEqual(netpause.current(self.kit.state_dir)["waitingFor"], ["Claude"])
        self.assertIsNone(self.kit.report("background reviews", "error", "Background reviews not started: "
                                          + probe.CLAUDE_UNREACHABLE), "the pause stands for it")
        self.kit.clock.move(seconds=netpause.SHOWN_AFTER)  # its record once the pause is a minute old
        netpause.tried(self.kit, self.kit.state_dir, ["Claude"])
        self.assertEqual([record["message"] for record in errors_api.read_errors(self.kit.state_dir)],
                         ["Can't reach Claude from this Mac · check the VPN or the network"])
        self.assertEqual(self.kit.files().count("background/claude-login.json"), 0, "no good answer is kept")


if __name__ == "__main__":
    unittest.main()
