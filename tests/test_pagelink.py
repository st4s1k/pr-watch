"""A PR notification's click opens its card in the dashboard, not GitHub (bin/core/pagelink.py): the route the page
reads, the page's address from the running server's run file, what prwatch.notify hands the app (--card) and the
plain notifier (-open), and the review timer's notes (bin/passnotes.py). No process started, nothing shown."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import pagelink  # noqa: E402
import passnotes  # noqa: E402
import prwatch  # noqa: E402

PAGE = "http://127.0.0.1:8123/?t=abc"                  # the dashboard that runs: its address with its token
PID = 4321                                             # its server's
API = {"name": "api", "repo": "acme/api", "host": "github.com"}


class PageLink(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def run_file(self, data):
        with open(os.path.join(self.state, pagelink.RUN_FILE), "w") as run:
            run.write(data if isinstance(data, str) else json.dumps(data))

    def test_a_cards_route_is_the_one_the_page_reads(self):
        self.assertEqual(pagelink.card("api", 209), "api/209")
        self.assertEqual(pagelink.card("api", "209"), "api/209")
        self.assertEqual(pagelink.card("api", 199, mine=True), "my-prs/api/199")

    def test_the_address_is_the_running_pages_at_that_route_and_none_while_none_runs(self):
        runs, stopped = (lambda state_dir: [PID]), (lambda state_dir: [])
        self.assertIsNone(pagelink.address(self.state, "api/209", runs), "no run file: no page")
        self.run_file("{not json")
        self.assertIsNone(pagelink.address(self.state, "api/209", runs), "a run file that does not read")
        self.run_file(["a", "list"])
        self.assertIsNone(pagelink.address(self.state, "api/209", runs))
        self.run_file({"pid": PID, "port": 8123})
        self.assertIsNone(pagelink.address(self.state, "api/209", runs), "no address in it")
        self.run_file({"pid": PID, "url": PAGE, "port": 8123, "token": "abc"})
        self.assertEqual(pagelink.address(self.state, "api/209", runs), PAGE + "#api/209")
        self.assertEqual(pagelink.address(self.state, "my-prs/my api/199", runs), PAGE + "#my-prs/my%20api/199")
        self.assertIsNone(pagelink.address(self.state, "api/209", stopped), "stopped idle: its file stays, no page")
        self.assertIsNone(pagelink.address(self.state, "api/209", lambda state_dir: [PID + 1]), "another server")

    def sent(self, app_exit, running=(PID,), **how):
        """The commands prwatch.notify ran, each answering `app_exit` for the app and 0 for terminal-notifier, while
        the dashboard servers `running` run."""
        ran = []

        def outside(command, timeout=60, **options):
            ran.append(command)
            return subprocess.CompletedProcess(command, app_exit if command[0] == "app" else 0, "", "")
        with mock.patch.dict(os.environ), mock.patch.object(prwatch, "app_notifier", return_value="app"), \
                mock.patch.object(prwatch, "notifier", return_value="terminal-notifier"), \
                mock.patch.object(prwatch, "outside", side_effect=outside), \
                mock.patch.object(prwatch, "dashboard_pids", return_value=list(running)):
            os.environ.pop("PR_WATCH_NOTIFIER_LOG", None)
            prwatch.notify({"title": "PR Watch", "state_dir": self.state}, "api #209: reply from james", **how)
        return ran

    def test_the_app_gets_the_card_and_github_stays_its_fallback(self):
        [app] = self.sent(0, url="https://github.com/acme/api/pull/209", card="api/209", group="api#209")
        self.assertEqual(app[app.index("--card") + 1], "api/209", "the app opens its window at the card")
        self.assertEqual(app[app.index("--url") + 1], "https://github.com/acme/api/pull/209", "an older app's click")

    def test_the_plain_notifier_opens_the_running_page_at_the_card_else_github(self):
        how = {"url": "https://github.com/acme/api/pull/209", "card": "api/209"}
        _, plain = self.sent(2, **how)                 # macOS has not asked the app yet: terminal-notifier
        self.assertEqual(plain[plain.index("-open") + 1], "https://github.com/acme/api/pull/209", "no page runs")
        self.run_file({"pid": PID, "url": PAGE, "port": 8123, "token": "abc"})
        _, plain = self.sent(2, **how)
        self.assertEqual(plain[plain.index("-open") + 1], PAGE + "#api/209")
        self.assertNotIn("--card", plain)
        _, plain = self.sent(2, running=(), **how)
        self.assertEqual(plain[plain.index("-open") + 1], "https://github.com/acme/api/pull/209", "the page stopped")

    def test_a_notification_with_no_pr_keeps_its_own_target(self):
        self.run_file({"pid": PID, "url": PAGE, "port": 8123, "token": "abc"})
        [app] = self.sent(0, url="https://github.com/acme/api/releases", group="pr-watch-update")
        self.assertNotIn("--card", app)
        _, plain = self.sent(2, url="https://github.com/acme/api/releases")
        self.assertEqual(plain[plain.index("-open") + 1], "https://github.com/acme/api/releases")

    def test_the_review_timers_notes_open_their_cards(self):
        config = {"state_dir": self.state, "repos": [API]}
        said = [("api PR 209: background review done", "api #209: review done: 1 finding"),
                ("web PR 77: background review done", "web #77: review done"),   # not watched now: no card
                ("api PR 209: background review started (tmux pr-watch-api-209)", None)]
        with mock.patch.object(prwatch, "notifications_on", return_value=True), \
                mock.patch.object(prwatch, "after_hours", return_value=False), \
                mock.patch.object(prwatch, "notify") as notify:
            passnotes.tell(config, said)
        self.assertEqual([(call.args[1], call.kwargs["card"], call.kwargs["url"]) for call in notify.call_args_list],
                         [("api #209: review done: 1 finding", "api/209", "https://github.com/acme/api/pull/209"),
                          ("web #77: review done", None, None)])
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertEqual(len(log.read().splitlines()), 3, "every line in the log")


if __name__ == "__main__":
    unittest.main()
