"""The memory PR Watch's review sessions take (bin/sessionmemory.py): each running pass's peak, read at each turn of
the sessions from its window's process and all under it, kept on its record and in sessions.log with its end, and a
queue's average of its last 10 passes, for the question before a worker past 4 (the maintainer: "above 4 the raise
question also says roughly what each extra worker costs"). No sandbox: a temporary state folder, what tmux and ps
answer given."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import prwatch  # noqa: E402
import rogue  # noqa: E402
import sessionhistory  # noqa: E402
import sessionmemory  # noqa: E402

T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)
RUNNING, ENDED = "pr-watch-api-215", "pr-watch-web-77"
PS = "  100     1  51200\n  101   100 102400\n  102   101  10240\n  200     1 999999\n  103   100 abc\n"   # KB


def ps(table=PS):
    return subprocess.CompletedProcess(["ps"], 0, table, "")


class Sample(unittest.TestCase):
    """A running pass's peak: its pane's process (100) and all under it (101, 102), never another's (200)."""

    def sessions(self, **running):
        return {RUNNING: dict({"repo": "api", "pr": 215, "session": "s-1"}, **running),
                ENDED: {"repo": "web", "pr": 77, "session": "s-2", "passEndedAt": "2026-10-06T13:00:00Z"}}

    def test_a_running_pass_keeps_its_highest_memory_in_mb(self):
        sessions = self.sessions()
        with mock.patch.object(rogue, "windows", return_value={RUNNING: {"pid": 100}, ENDED: {"pid": 200}}), \
                mock.patch.object(prwatch, "outside", return_value=ps()) as called:
            sessionmemory.sample(sessions)
        self.assertEqual(sessions[RUNNING]["peakMB"], 160, "50 + 100 + 10 MB: the pane's process and all under it")
        self.assertNotIn("peakMB", sessions[ENDED], "a pass that ended is not read again")
        self.assertEqual(called.call_args[0][0], ["ps", "-A", "-o", "pid=,ppid=,rss="], "one ps call for them all")
        with mock.patch.object(rogue, "windows", return_value={RUNNING: {"pid": 100}}), \
                mock.patch.object(prwatch, "outside", return_value=ps("  100     1  20480\n")):
            sessionmemory.sample(sessions)
        self.assertEqual(sessions[RUNNING]["peakMB"], 160, "lower now: the peak stays")
        with mock.patch.object(rogue, "windows", return_value={RUNNING: {"pid": 100}}), \
                mock.patch.object(prwatch, "outside", return_value=ps("  100     1 307200\n")):
            sessionmemory.sample(sessions)
        self.assertEqual(sessions[RUNNING]["peakMB"], 300, "higher now: the new peak")

    def test_nothing_is_read_without_a_running_pass_and_nothing_breaks_a_turn(self):
        sessions = {ENDED: self.sessions()[ENDED]}
        with mock.patch.object(rogue, "windows") as windows, mock.patch.object(prwatch, "outside") as outside:
            sessionmemory.sample(sessions)
        self.assertEqual((windows.call_count, outside.call_count), (0, 0), "no tmux and no ps call")
        for answer in (None, {}, {"pr-watch-other-1": {"pid": 100}}, {RUNNING: {"pid": None}}):
            sessions = self.sessions()
            with self.subTest(answer=answer), mock.patch.object(rogue, "windows", return_value=answer), \
                    mock.patch.object(prwatch, "outside", return_value=ps()):
                sessionmemory.sample(sessions)
                self.assertNotIn("peakMB", sessions[RUNNING], "no window known: no peak")
        sessions = self.sessions()
        with mock.patch.object(rogue, "windows", side_effect=subprocess.TimeoutExpired(["tmux"], 30)):
            sessionmemory.sample(sessions)                # a tmux call that hangs: the turn goes on
        with mock.patch.object(rogue, "windows", return_value={RUNNING: {"pid": 100}}), \
                mock.patch.object(prwatch, "outside", return_value=subprocess.CompletedProcess(["ps"], 1, "", "no")):
            sessionmemory.sample(sessions)
        self.assertNotIn("peakMB", sessions[RUNNING], "ps failed: nothing")

    def test_the_turn_of_the_sessions_samples_them(self):
        """background.settle(): a cycle's end and the review timer's minute both read it, under the sessions' lock."""
        sessions = {RUNNING: {"repo": "api", "pr": 215}}
        with mock.patch.object(background, "settle_one", return_value=[]), \
                mock.patch.object(sessionmemory, "sample") as sample:
            background.settle({"state_dir": "/nowhere"}, sessions, T0)
        sample.assert_called_once_with(sessions)


class History(unittest.TestCase):
    """The peak goes into sessions.log with the pass's end; a queue's average counts its own passes only."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [], "auto_review": {}, "notifications": False}

    def pass_of(self, n, kind, peak, minutes):
        record = {"name": f"pr-watch-api-{n}", "repo": "api", "pr": n, "session": f"s-{n}", "kind": kind,
                  **({"peakMB": peak} if peak is not None else {})}
        sessionhistory.started(self.config, record, T0 + timedelta(minutes=minutes), job="review")
        sessionhistory.ended(self.config, record, "finished", T0 + timedelta(minutes=minutes + 1))

    def test_the_end_line_carries_the_peak_and_the_book_reads_it(self):
        self.pass_of(1, "full", 410, 0)
        self.pass_of(2, "full", None, 5)
        [first, second] = sessionhistory.book(self.config)
        self.assertEqual((first["peakMB"], second["peakMB"]), (410, None), "none sampled: none written")
        with open(sessionhistory.path_of(self.config)) as log:
            self.assertEqual(sum('"peakMB"' in line for line in log), 1)

    def test_each_queue_averages_its_last_10_passes_and_says_nothing_with_fewer_than_3(self):
        self.pass_of(1, "full", 300, 0)
        self.pass_of(2, "mine_first", 900, 1)
        self.assertIsNone(sessionmemory.per_review(self.config, "prs"), "1 pass: not known yet")
        self.pass_of(3, "recheck", 500, 2)
        self.assertIsNone(sessionmemory.per_review(self.config, "prs"), "2 passes: not known yet")
        self.pass_of(4, "full", None, 3)                  # from before the peak was kept: not counted
        self.pass_of(5, "conflict", 2000, 4)              # a conflict pass is no review
        self.pass_of(6, "full", 400, 5)
        self.assertEqual(sessionmemory.per_review(self.config, "prs"), {"mb": 400, "reviews": 3})
        self.assertIsNone(sessionmemory.per_review(self.config, "mine"), "My PRs: its own passes, 1 so far")
        for n in range(7, 17):                            # ten more at 100 MB: the oldest ones drop out
            self.pass_of(n, "recheck", 100, n)
        self.assertEqual(sessionmemory.per_review(self.config, "prs"), {"mb": 100, "reviews": 10})
        self.pass_of(20, "mine_recheck", 600, 30)
        self.pass_of(21, "description", 300, 31)
        self.assertEqual(sessionmemory.per_review(self.config, "mine"), {"mb": 600, "reviews": 3})

    def test_a_session_reopened_later_counts_once_with_its_pass(self):
        for n in (1, 2, 3):
            self.pass_of(n, "full", 300, n)
        reopened = {"name": "pr-watch-api-1-open", "repo": "api", "pr": 1, "session": "s-1", "kind": "full",
                    "peakMB": 3000}
        sessionhistory.started(self.config, reopened, T0 + timedelta(minutes=10), job="reopened")
        sessionhistory.ended(self.config, reopened, "End session", T0 + timedelta(minutes=11))
        self.assertEqual(sessionmemory.per_review(self.config, "prs"), {"mb": 300, "reviews": 3})


if __name__ == "__main__":
    unittest.main()
