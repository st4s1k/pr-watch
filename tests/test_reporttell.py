"""A report a private review files (pr-watch-ctl.sh report) goes to the PR's ticket's session and to pr-watch-dev when
one runs, one line each naming the record; any other report stays a record only (bin/reporttell.py, its words
devtell.reported()). The maintainer, 2026-10-16: "and it in return communicates issues to you", "what can be automated
should be automated". No sandbox: temporary folders, a fake session list and the send given."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import devtell  # noqa: E402
import prwatch  # noqa: E402
import reporttell  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402

T0 = datetime(2026, 10, 16, 21, 0, tzinfo=timezone.utc)
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
WINDOW = reviews.session_name("api", 107)
TEXT = "the hook refused gh pr diff twice"


def session(name, cwd="/work/api"):
    return {"pid": 1000 + sum(map(ord, name)), "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False,
            "tmux": "", "pr_watch": False, "headless": False, "messaging": True, "since": "2026-10-16T20:00:00Z"}


class Told(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [API]}
        os.makedirs(reviews.home(self.config))
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 107)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 107), "w") as out:
            json.dump({"head": "1" * 40, "branch": "API-12-retry", "ticket": "API-12", "findings": []}, out)
        self.window(WINDOW, private=True)
        self.ticket = session("API-12")
        self.found = [self.ticket, session("pr-watch-dev", "/work/pr-watch")]
        self.sent = []

    def window(self, name, private, kept="sessions.json"):
        path = reviews.home(self.config, kept)
        records = reviews.load(path, {})
        records[name] = {"session": "review-1", "repo": "api", "pr": 107, **({"private": True} if private else {})}
        prwatch.write_json(path, records)

    def claim(self):
        key = ticketsession.of_pr(self.config, "api", 107, selfreview.read(self.config, "api", 107))["key"]
        ticketsession.claim(self.config, key, self.ticket, "test", T0, by="session")

    def send(self, config, target, text):
        self.sent.append((target["name"], target["cwd"], text))
        return "sent", ""

    def tell(self, background=WINDOW):
        return reporttell.tell(self.config, background, "ea7258966106", TEXT, send=self.send, found=self.found)

    def test_a_private_reviews_report_goes_to_its_ticket_session_and_to_pr_watch_dev(self):
        self.claim()
        self.assertEqual(self.tell(), ["API-12", "pr-watch-dev"])
        line = f"API-12 review of #107 reported: {TEXT} (record ea7258966106)"
        self.assertEqual(self.sent, [
            ("API-12", "/work/api", line),
            ("pr-watch-dev", "/work/pr-watch",
             line + " Answer API-12, the ticket's session, never the review: a review ends with its pass.")])

    def test_with_no_pr_watch_dev_only_the_ticket_session_hears_it(self):
        self.claim()
        self.found = [self.ticket]
        self.assertEqual(self.tell(), ["API-12"])
        self.assertEqual([text for _, _, text in self.sent],
                         [f"API-12 review of #107 reported: {TEXT} (record ea7258966106)"])

    def test_a_reopened_private_review_is_one_too(self):
        self.claim()
        self.window(reviews.reopened_name("api", 107), private=True, kept="reopened.json")
        self.assertEqual(reporttell.tell(self.config, reviews.reopened_name("api", 107), "ea7258966106", TEXT,
                                         send=self.send, found=self.found), ["API-12", "pr-watch-dev"])

    def test_a_review_of_a_pr_no_ticket_session_made_sends_nothing(self):
        self.assertEqual(self.tell(), [])
        self.assertEqual(self.sent, [])

    def test_a_report_from_any_other_session_stays_a_record_only(self):
        self.claim()
        self.window(WINDOW, private=False)                # a public review of the same PR
        for background in (WINDOW, "", "pr-watch+dev-api-107"):
            self.assertEqual(self.tell(background), [], background)
        self.assertEqual(self.sent, [])

    def test_the_hook_starts_its_own_process_only_for_a_private_reviews_report(self):
        record = {"id": "ea7258966106"}
        with mock.patch.object(reporttell.devhands, "spawn") as spawn:
            reporttell.filed(self.config, record, TEXT, "")
            reporttell.filed(self.config, record, TEXT, "pr-watch-web-9")
            spawn.assert_not_called()
            reporttell.filed(self.config, record, TEXT, WINDOW)
        spawn.assert_called_once_with(os.path.abspath(reporttell.__file__), self.config["state_dir"], WINDOW,
                                      "ea7258966106", TEXT)


class Hooked(unittest.TestCase):

    def test_pr_watch_ctl_reports_command_line_hooks_it(self):
        with open(os.path.join(REPO, "bin", "errorsctl.py")) as source:
            self.assertIn("reporttell.register(prwatch.HOST)", source.read())


class Words(unittest.TestCase):

    def test_the_line_is_the_fixed_template(self):
        self.assertEqual(devtell.reported("API-12", 107, " refused twice ", "2a9b46c5eaf3"),
                         "API-12 review of #107 reported: refused twice (record 2a9b46c5eaf3)")


if __name__ == "__main__":
    unittest.main()
