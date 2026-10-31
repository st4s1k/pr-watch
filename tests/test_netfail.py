"""A fix session's GitHub step that fails on the network (bin/fixpush/netfail.py): reported, the pause begins, and once
the health check is green the session is told again, once. In one process, the probes mocked: seconds."""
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
import pausedstart  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
from fixpush import api as fixpush, netfail  # noqa: E402
from netpause import api as netpause  # noqa: E402
from thread import api as thread  # noqa: E402

TIMEOUT = "Post https://github.com/api/v3/graphql: dial tcp 10.0.0.1:443: i/o timeout"
REFUSED = "HTTP 422: Validation Failed (https://api.github.com/repos/acme/api/pulls/9/comments)"
NOW = prwatch.parse_stamp("2026-10-26T23:18:00Z")


class NetFail(unittest.TestCase):

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="netfail-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.state = os.path.join(folder, "state")
        os.makedirs(self.state)
        self.config = {"state_dir": self.state, "check_interval": 60,
                       "repos": [{"name": "api", "host": "github.com"}]}

    def green(self, minutes=5):
        with mock.patch.object(pausedstart.health, "failing", return_value=[]), \
                mock.patch.object(prwatch, "ask_check"), \
                mock.patch.object(pushfixes.FixTop, "clear_wait") as cleared:
            self.assertFalse(pausedstart.still_paused(self.config, NOW + timedelta(minutes=minutes)))
        return cleared

    def said(self):
        return [one for one in thread.of(self.state, "api", 9).get("log") or [] if one["kind"] == thread.PUSH]

    def test_a_description_edit_that_timed_out_pauses_and_on_green_the_session_is_told_once(self):
        code, _ = netfail.report(pushfixes.FIX_TOP, self.config, "api", 9, "description", TIMEOUT, NOW)
        self.assertEqual(code, 0)
        self.assertTrue(netpause.on(self.state), "the pause began from the report")
        self.assertEqual(self.said(), [], "not told while the network is down")
        cleared = self.green()
        said = self.said()
        self.assertEqual(len(said), 1)
        self.assertIn("the edit of the PR's description", said[0]["text"])
        self.assertIn("post-replies api 9", said[0]["text"])
        cleared.assert_called_once_with(self.config, "api", 9, netfail.BY)
        self.assertNotIn("netFailed", fixpush.of(self.state, "api", 9))
        self.assertEqual(netfail.go_on(pushfixes.FIX_TOP, self.config, NOW), [], "told once")
        self.assertEqual(len(self.said()), 1)

    def test_a_reply_post_that_timed_out_is_told_again_on_green(self):
        netfail.report(pushfixes.FIX_TOP, self.config, "api", 9, "replies", "Get https://api.github.com: net/http: TLS handshake timeout", NOW)
        self.green()
        self.assertIn("Post them with", self.said()[0]["text"])

    def test_a_push_is_no_step_of_a_session_any_more(self):
        """PR Watch pushes (bin/apppush/): a session reports only its replies and its description."""
        code, said = netfail.report(pushfixes.FIX_TOP, self.config, "api", 9, "push", TIMEOUT, NOW)
        self.assertEqual((code, said), (1, "push is not a step I know: say replies or description"))
        self.assertFalse(netpause.on(self.state))

    def test_a_refused_reply_is_not_the_network(self):
        code, said = netfail.report(pushfixes.FIX_TOP, self.config, "api", 9, "replies", REFUSED, NOW)
        self.assertEqual(code, 1)
        self.assertIn("not the network", said)
        self.assertFalse(netpause.on(self.state))
        self.assertEqual(fixpush.of(self.state, "api", 9), {})
        self.assertEqual(netfail.go_on(pushfixes.FIX_TOP, self.config, NOW), [])


if __name__ == "__main__":
    unittest.main()
