"""A review session with nothing left to answer ends by itself (bin/sessionend.py): a clean private review's window
ends at the turn after its end, one with open findings when its last finding is marked, one a channel holds stays,
and each end is a line in actions.log with its why. No sandbox: a temporary state folder, tmux's answers given (a
window runs until it is killed), the clock fixed."""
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
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import background  # noqa: E402
import channel  # noqa: E402
import jobwait  # noqa: E402
import mine  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import sessionend  # noqa: E402

STARTED, ENDED, NEXT_TURN = "2026-10-04T09:50:00Z", "2026-10-04T10:00:00Z", "2026-10-04T10:01:00Z"
NAME = "pr-watch-api-215"
ENDED_CLEAN = "api PR 215: private review session ended: nothing to answer (nothing open at abc1234) (tmux pr-watch-api-215)"
ENDED_MARKED = ("api PR 215: private review session ended: nothing to answer (every finding is marked done or not "
                "relevant at abc1234) (tmux pr-watch-api-215)")
STAYS = "api PR 215: private review finished; tmux pr-watch-api-215 stays open 30 min for questions"


class Finished(unittest.TestCase):
    """api #215's private review (session s-1) ended its pass at ENDED; its window still runs."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "notifications": False, "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]}
        os.makedirs(background.home(self.config))
        self.windows, self.clients = {NAME}, set()
        for patch in (mock.patch.object(background, "tmux", side_effect=self.tmux),
                      mock.patch.object(background, "server_of",
                                        side_effect=lambda name, *_: background.SERVER if name in self.windows else None),
                      mock.patch.object(background, "dead", return_value=None),
                      mock.patch.object(background, "kill", side_effect=self.windows.discard),
                      mock.patch.object(presence, "transcript", return_value=None),     # no Claude Code log to read
                      mock.patch.object(jobwait, "ended"),                               # no update waits
                      mock.patch.dict(os.environ, {"PR_WATCH_NOW": NEXT_TURN})):
            patch.start()
            self.addCleanup(patch.stop)
        self.sessions({NAME: {"name": NAME, "repo": "api", "pr": 215, "session": "s-1", "startedAt": STARTED,
                              "passEndedAt": ENDED, "limit": 30, "stay": 30, "private": True, "head": "abc1234",
                              "where": self.state}})

    def tmux(self, *args, server=None):
        """tmux list-clients: a line per window someone has open; no other call reaches tmux here."""
        self.assertEqual(args[:3], ("list-clients", "-t", f"={NAME}"))
        return subprocess.CompletedProcess(args, 0, "client-1\n" if NAME in self.clients else "", "")

    def sessions(self, records=None):
        path = background.home(self.config, "sessions.json")
        if records is not None:
            background.save_sessions(self.config, records)
        return background.load(path, {})

    def review(self, *marks, at=ENDED):
        """api #215's record, written by the pass at `at`: one finding per mark ("": open)."""
        path = selfreview.record_path(self.config, "api", 215)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        prwatch.write_json(path, {"repo": "api", "pr": 215, "head": "abc1234def", "reviewedAt": at, "findings": [
            {"id": f"f{n}", "file": "a.py", "line": n, "problem": "p", "fix": "f", "since": "new", "mark": mark}
            for n, mark in enumerate(marks, 1)]})

    def turn(self, now=NEXT_TURN):
        """The review timer's turn: the lines it said."""
        records = self.sessions()
        said = background.settle(self.config, records, prwatch.parse_stamp(now))
        self.sessions(records)
        return [line for line, _ in said]

    def logged(self):
        try:
            with open(os.path.join(self.state, "actions.log")) as log:
                return [line.split(" ", 1)[1].rstrip("\n") for line in log]
        except FileNotFoundError:
            return []

    def card(self):
        return sessionend.past(self.config, {}, "api", 215, {"sessions": self.sessions()})


class Clean(Finished):

    def test_a_clean_pass_ends_its_session_at_once(self):
        self.review()
        self.assertEqual(self.turn(), ["api PR 215: private review finished", ENDED_CLEAN])
        self.assertEqual((self.windows, self.sessions()), (set(), {}), "not 30 min later")
        self.assertEqual(self.card()["ended"], "session ended: nothing to answer")

    def test_findings_all_marked_at_its_end_end_it_too(self):
        self.review("done", "not relevant")
        self.assertEqual(self.turn(), ["api PR 215: private review finished", ENDED_MARKED])
        self.assertEqual(self.windows, set())

    def test_one_fixed_locally_says_ready_to_push(self):
        self.review("done", selfreview.LOCALLY)
        self.assertIn("api PR 215: private review session ended: nothing to answer (ready to push: f2 fixed locally "
                      "against abc1234, nothing left open; a push of exactly that change needs no new review) "
                      "(tmux pr-watch-api-215)", self.turn())

    def test_a_window_someone_has_open_ends_once_they_leave(self):
        self.review()
        self.clients.add(NAME)                            # the dashboard's terminal, or tmux attach
        self.assertEqual(self.turn(), [STAYS])
        self.clients.clear()
        self.assertEqual(self.turn(), [ENDED_CLEAN])
        self.assertEqual(self.windows, set())

    def test_reopening_its_session_forgets_that_it_ended(self):
        self.review()
        self.turn()
        sessionend.forget(self.config, "api", 215)
        self.assertIsNone(self.card()["ended"], "a reopened session that closes again ends for its own reason")

    def test_a_reopen_that_fails_keeps_the_note(self):
        self.review()
        self.turn()
        failing = lambda *args, server=None: subprocess.CompletedProcess(args, 1, "", "no server")  # noqa: E731
        with mock.patch.object(background, "tmux", side_effect=failing), \
                mock.patch.object(background, "reopenable", return_value=""), \
                mock.patch.object(background, "tool", return_value="/bin/false"):
            with self.assertRaises(background.Nothing):
                background.reopen(self.config, "api", 215)
        self.assertEqual(self.card()["ended"], "session ended: nothing to answer")


class OpenFindings(Finished):

    def test_open_findings_stay_their_time_and_the_last_mark_on_the_card_ends_it(self):
        self.review("", "", "done")
        self.assertEqual(self.turn(), [STAYS])
        self.assertEqual(self.windows, {NAME})
        mark = lambda finding: mine.mark_finding(self.config, {"repo": "api", "pr": 215, "id": finding, "mark": "done"})  # noqa: E731
        self.assertTrue(mark("f1")[0])
        self.assertEqual(self.windows, {NAME}, "one finding is still open")
        self.assertTrue(mark("f2")[0])
        self.assertEqual((self.windows, self.sessions()), (set(), {}), "at once, not at the timer's next turn")
        self.assertIn(ENDED_MARKED, self.logged())
        self.assertEqual(self.card()["ended"], "session ended: nothing to answer")
        jobwait.ended.assert_called_with(self.config)

    def test_open_findings_close_after_their_time_as_before(self):
        self.review("")
        self.turn()
        self.assertEqual(self.turn("2026-10-04T10:31:00Z"),
                         ["api PR 215: private review session ended: its 30 min open for questions are over "
                          "(tmux pr-watch-api-215)"])
        self.assertIsNone(self.card()["ended"], "the card's note is only for nothing to answer")

    def test_a_mark_that_leaves_one_open_or_opens_one_again_ends_nothing(self):
        self.review("")
        self.turn()
        self.assertEqual(sessionend.now(self.config, "api", 215), [])
        self.assertTrue(mine.mark_finding(self.config, {"repo": "api", "pr": 215, "id": "f1", "mark": ""})[0])
        self.assertEqual(self.windows, {NAME})

    def test_end_session_says_why_in_actions_log(self):
        self.review("")
        self.assertEqual(background.end(self.config, "api", 215), (True, "api #215: session closed"))
        self.assertIn("api PR 215: private review session ended: closed from the dashboard "
                      "(tmux pr-watch-api-215)", self.logged())


class Kept(Finished):

    def test_a_session_a_channel_holds_stays(self):
        self.review()
        channel.save(self.config, {"api#215": {"name": "api-215", "repo": "api", "pr": 215, "tmux": NAME,
                                               "session": "s-1", "file": os.path.join(self.state, "c.md")}})
        self.assertEqual(self.turn(), [STAYS])
        self.assertEqual(self.turn("2026-10-04T10:45:00Z"), [], "past its 30 min too: it ends with its channel")
        self.assertEqual(self.windows, {NAME})

    def test_a_channel_not_joined_yet_keeps_it_until_the_channel_closes(self):
        self.review("")                                   # its findings opened the channel; the review joins it soon
        channel.save(self.config, {"api#215": {"name": "api-215", "repo": "api", "pr": 215, "auto": True,
                                               "file": os.path.join(self.state, "c.md")}})
        self.turn()
        self.assertTrue(mine.mark_finding(self.config, {"repo": "api", "pr": 215, "id": "f1", "mark": "done"})[0])
        self.assertEqual(self.windows, {NAME}, "the join would type into it; the channel closes for nothing left first")
        channel.save(self.config, {"api#215": {"name": "api-215", "repo": "api", "pr": 215, "closed": NEXT_TURN}})
        self.assertEqual(self.turn(), [ENDED_MARKED])

    def test_a_pass_that_recorded_nothing_keeps_its_time(self):
        self.review(at="2026-10-04T09:00:00Z")            # an earlier pass's clean record: this one ended --none
        self.assertEqual(self.turn(), [STAYS])
        self.assertEqual(self.windows, {NAME})

    def test_other_peoples_prs_keep_their_time(self):
        records = self.sessions()
        records[NAME].pop("private")
        self.sessions(records)
        self.review()
        self.assertEqual(self.turn(), ["api PR 215: background review finished; tmux pr-watch-api-215 stays open 30 min "
                                       "for questions"], "a pass ready for your approval may be asked why")

    def test_a_window_gone_says_so(self):
        self.review("")
        self.turn()
        self.windows.clear()
        self.assertEqual(self.turn(), ["api PR 215: private review session ended: its window was closed "
                                       "(tmux pr-watch-api-215)"])


if __name__ == "__main__":
    unittest.main()
