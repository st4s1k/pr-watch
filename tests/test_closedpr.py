"""An answer on a PR merged or closed is refused (bin/closedpr.py): ack, not-mine, reply and claim change nothing,
exit 1 and say where the ticket's open items are. On 2026-10-09 a ticket's session, told findings on three new PRs,
acked the PR it was started for, merged an hour before. No sandbox: temporary folders, GitHub's answer given."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import answers  # noqa: E402
import cardread  # noqa: E402
import claims  # noqa: E402
import closedpr  # noqa: E402
import devtell  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import threadreply  # noqa: E402
from tickets import ticketroot  # noqa: E402
import ticketsession  # noqa: E402
from core import github  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 9, 17, 40, tzinfo=timezone.utc)
WHO = {"session": "id-API-12", "name": "API-12", "pid": 4242}


def finding(one):
    return {"id": one, "file": "src/app.py", "problem": f"Problem {one}."}


def github_says(state, branch="feature/API-4673", title="API-4673 Retry the call"):
    """A read of GitHub that answers the PR's state, and the calls it got."""
    calls = []

    def read(host, *args):
        calls.append((host,) + args)
        return {"state": state, "headRefName": branch, "title": title}
    read.calls = calls
    return read


class ClosedPr(unittest.TestCase):
    """api #193 (subtask API-4673 of story API-3937) merged; #195 to #197, its other subtasks' PRs, are open with
    findings; web #12 is the story's too, its own session's in web."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patcher = mock.patch.object(ticketroot, "spawn", mock.Mock(side_effect=AssertionError("Jira asked")))
        patcher.start()
        self.addCleanup(patcher.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "reference_repos": [], "auto_review": {}, "auto_fix": {"on": True},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"},
                                 {"name": "web", "repo": "acme/web", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.api = self.config["repos"][0]
        for subtask in ("API-4672", "API-4673", "API-4674", "API-4675", "API-4676"):
            ticketroot.keep(self.config, subtask, {"story": "API-3937", "from": "jira"})
        self.review("api", 193, "API-4673", ["f1"])
        self.review("api", 195, "API-4672", ["f1", "f2", "f3", "f4"])
        self.review("api", 196, "API-4674", ["f1", "f2"])
        self.review("api", 197, "API-4675", ["f1"])
        self.review("api", 198, "API-9999", ["f1"])       # another story: not named
        self.review("web", 12, "API-4676", ["f2"])
        self.cards({"api": [195, 196, 197, 198], "web": [12]})

    def review(self, repo_name, number, ticket, ids):
        where = selfreview.record_path(self.config, repo_name, number)
        os.makedirs(os.path.dirname(where), exist_ok=True)
        with open(where, "w") as out:
            json.dump({"head": "1" * 40, "branch": f"feature/{ticket}", "title": f"{ticket} Change",
                       "findings": [finding(one) for one in ids]}, out)

    def cards(self, mine):
        """The cards of the last check: your open PRs per repo."""
        with open(cardread.path(self.config), "w") as out:
            json.dump({"fetchedAt": "2026-10-09T17:30:00Z", "repos": {
                name: {"name": name, "mine": [{"number": number, "branch": "", "title": ""} for number in numbers]}
                for name, numbers in mine.items()}}, out)

    def told(self, number, ids):
        """PR Watch told the ids of the PR to API-12."""
        thread.told(self.config["state_dir"], "api", number, ids, T0)
        devtell.change(self.config, "api", number, {"told": {"session": WHO["session"], "name": WHO["name"],
                                                             "at": T0.strftime("%Y-%m-%dT%H:%M:%SZ"),
                                                             "status": "delivered"}})

    def test_a_merged_pr_says_where_the_tickets_open_findings_are(self):
        self.assertEqual(closedpr.refusal(self.config, self.api, 193, github_says("MERGED")),
                         "api #193 is merged. Open for API-3937 in api: #195 f1–f4, #196 f1 f2, #197 f1.")

    def test_a_closed_pr_says_closed(self):
        self.assertTrue(closedpr.refusal(self.config, self.api, 193, github_says("CLOSED")).startswith(
            "api #193 is closed. Open for API-3937 in api: "))

    def test_an_open_pr_or_a_state_that_does_not_read_is_not_refused(self):
        read = github_says("OPEN")
        self.assertIsNone(closedpr.refusal(self.config, self.api, 195, read))
        self.assertEqual(read.calls, [("github.com", "pr", "view", "195", "-R", "acme/api", "--json",
                                       "state,headRefName,title")])
        self.assertIsNone(closedpr.refusal(self.config, self.api, 195, mock.Mock(side_effect=RuntimeError("offline"))))

    def test_an_item_told_and_settled_since_is_not_named(self):
        thread.told(self.config["state_dir"], "api", 195, ["f5"], T0)   # told, then fixed: gone from the review
        self.assertIn("Open for API-3937 in api: #195 f1–f4, #196",
                      closedpr.refusal(self.config, self.api, 193, github_says("MERGED")))

    def test_nothing_open_on_the_ticket_says_so(self):
        for number, ticket in ((195, "API-4672"), (196, "API-4674"), (197, "API-4675")):
            self.review("api", number, ticket, [])
        self.review("web", 12, "API-4676", [])
        self.assertEqual(closedpr.refusal(self.config, self.api, 193, github_says("MERGED")),
                         "api #193 is merged. Nothing is open for API-3937 in api.")

    def test_a_pr_with_no_ticket_names_no_other(self):
        os.remove(selfreview.record_path(self.config, "api", 193))
        self.assertEqual(closedpr.refusal(self.config, self.api, 193,
                                          github_says("MERGED", "feature/retry", "Retry the call")),
                         "api #193 is merged. Nothing changed.")

    def test_its_ticket_comes_from_github_when_no_private_review_is_kept(self):
        os.remove(selfreview.record_path(self.config, "api", 193))
        self.assertIn("Open for API-3937 in api: #195 f1–f4",
                      closedpr.refusal(self.config, self.api, 193, github_says("MERGED")))

    def test_spans_join_three_or_more_in_a_row(self):
        self.assertEqual(closedpr.spans(["f1", "f2", "f3", "f4", "f6", "f7", "check:test", "c14701"]),
                         "f1–f4 f6 f7 check:test c14701")

    def run_main(self, module, argv, read=None, window=""):
        """(exit code, printed) of module.main() with argv, as API-12 runs it (window: as #193's review, from the
        window PR Watch started), GitHub saying #193 merged (read: that read)."""
        printed = io.StringIO()
        with mock.patch.object(sys, "argv", ["x"] + argv), mock.patch.object(prwatch, "load", lambda: self.config), \
                mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": window}), \
                mock.patch.object(github, "once", read or github_says("MERGED")), \
                mock.patch.object(answers.caller, "who", lambda listed: dict(WHO)), \
                mock.patch.object(claims.threadcarry, "spawn"), redirect_stdout(printed), \
                self.assertRaises(SystemExit) as stopped:
            module.main()
        return stopped.exception.code, printed.getvalue().strip()

    def test_ack_not_mine_reply_and_claim_on_a_merged_pr_change_nothing(self):
        self.told(193, ["f1"])                          # without the refusal, each of these would be kept
        said = "api #193 is merged. Open for API-3937 in api: #195 f1–f4, #196 f1 f2, #197 f1."
        for module, argv in ((answers, ["ack", "api", "193"]), (answers, ["not-mine", "api", "193", "Not mine."]),
                             (threadreply, ["api", "193", "f1", "Fixed it."]), (claims, ["claim", "api", "193"])):
            with self.subTest(argv=argv):
                self.assertEqual(self.run_main(module, argv), (1, said))
        entry = thread.of(self.config["state_dir"], "api", 193)
        self.assertEqual(thread.answers_of(entry), {})
        self.assertEqual(entry.get("log") or [], [])
        self.assertNotIn(WHO["session"], json.dumps(ticketsession.read(self.config)))

    def test_the_review_of_a_merged_pr_is_told_only_that_nothing_changed(self):
        self.assertEqual(self.run_main(threadreply, ["api", "193", "f1", "Still there."], window="pr-watch-api-193"),
                         (1, "api #193 is merged. Nothing changed."))
        self.assertEqual(thread.of(self.config["state_dir"], "api", 193).get("log") or [], [])

    def test_unclaim_of_a_merged_pr_stays_allowed(self):
        read = github_says("MERGED")
        code, printed = self.run_main(claims, ["unclaim", "api", "193"], read)
        self.assertNotIn("is merged", printed)
        self.assertEqual(read.calls, [])


if __name__ == "__main__":
    unittest.main()
