"""A session of PR Watch's own that no record knows ends once its ticket is closed in Jira, its PR merged or closed and
it idle over an hour (bin/devsession/stale.py); one idle less, with its PR open, its ticket not closed or a record of its own
stays. The maintainer (2026-10-24): a session on a closed subtask, PR #107 merged, idle four days, was ended by hand.
Temporary state folder, a fake session list, the clock given; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import files  # noqa: E402
import devend  # noqa: E402
from devsession import stale  # noqa: E402
import devstart  # noqa: E402
from tickets import read  # noqa: E402

NOW = datetime(2026, 10, 24, 20, 0, tzinfo=timezone.utc)
REPO = {"name": "team-repo", "repo": "team/repo", "host": "github.com"}


def row(idle_for, **more):
    since = (NOW - idle_for).strftime("%Y-%m-%dT%H:%M:%SZ")
    return dict({"session": "s-107", "name": "API-4814 · Fixing #107", "tmux": "pr-watch+dev-team-repo-107",
                 "busy": False, "by_pr_watch": True, "since": since}, **more)


class Stale(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-stale-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [REPO]}
        self.rows = {"API-4814": "done"}
        self.closed = mock.patch.object(devend, "close", return_value="x")
        self.closed_call = self.closed.start()
        self.addCleanup(self.closed.stop)
        self.merged = {"word": "merged", "branch": "b", "title": "t"}

    def due(self, *sessions, merged="default"):
        files.write_json(read.path(self.state), {"rows": [{"key": key, "category": category}
                                                          for key, category in self.rows.items()]})
        gone = self.merged if merged == "default" else merged

        class Top(devend.DevTop):
            def state(self, repo, number):
                return gone
        return stale.due(Top(), self.config, NOW, lambda: list(sessions))

    def test_an_idle_session_with_no_record_on_a_closed_ticket_and_a_merged_pr_ends_with_one_line(self):
        self.assertEqual(self.due(row(timedelta(hours=2))),
                         ["team-repo #107: the session on API-4814 ended: ticket closed, PR merged or closed, idle 2 h"])
        self.assertEqual(self.closed_call.call_args.args[1:3][0], "API-4814")

    def test_a_session_under_the_name_table_s_name_is_read_the_same(self):
        new = row(timedelta(hours=2), name="fix-API-4814-team-repo-107", tmux="fix-API-4814-team-repo-107-2")
        self.assertEqual(self.due(new),
                         ["team-repo #107: the session on API-4814 ended: ticket closed, PR merged or closed, idle 2 h"])
        self.assertEqual(self.due(row(timedelta(hours=2), tmux="plan-API-4814-team-repo")), [], "no PR: no fix session")

    def test_it_stays_idle_half_an_hour_with_an_open_pr_busy_or_a_ticket_not_closed(self):
        for sessions, more in (([row(timedelta(minutes=30))], {}), ([row(timedelta(hours=2))], {"merged": None}),
                               ([row(timedelta(hours=2), busy=True)], {})):
            self.assertEqual(self.due(*sessions, **more), [])
        self.rows = {"API-4814": "indeterminate"}
        self.assertEqual(self.due(row(timedelta(hours=2))), [])
        self.closed_call.assert_not_called()

    def test_a_session_with_a_record_is_devends(self):
        files.write_json(devstart.path(self.config),
                         {"api#107": {"session": "s-107", "ticket": "API-4814", "state": "started"}})
        self.assertEqual(self.due(row(timedelta(hours=2))), [])
        self.closed_call.assert_not_called()

    def test_the_dev_top_has_every_name_stale_asks_of_the_top(self):
        names = ("starts", "close", "watched", "state")
        self.assertEqual([name for name in names if not hasattr(devend.DEV_TOP, name)], [],
                         "the four names bin/devsession/top.py lists")


if __name__ == "__main__":
    unittest.main()
