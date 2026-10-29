"""Every Claude session PR Watch starts, live or ended (bin/reviews/history.py): sessions.log, a line per start and end,
read back as one session each, across the archive of the logs' days, and a session no record holds any more ended at each check. Plain
functions, a temporary state folder, the clock given. Seconds. The rogue sessions and the Sessions sheet:
tests/test_sessionhistory.py."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from core.clock import STAMP  # noqa: E402
from logs import api as logs  # noqa: E402
from reviews import api, history  # noqa: E402

T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)
NAME = "review-api-215"


def at(minutes=0):
    return (T0 + timedelta(minutes=minutes)).strftime(STAMP)


def record(**more):
    return dict({"name": NAME, "repo": "api", "pr": 215, "session": "s-1", "head": "1a2b3c4d5e", "limit": 30,
                 "stay": 30, "startedAt": at()}, **more)


class Case(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [], "auto_review": {}, "notifications": False}

    def lines(self):
        with open(os.path.join(self.state, "sessions.log")) as log:
            return [json.loads(line) for line in log]

    def books(self):
        return [api.home(self.config, f"{kept}.json") for kept in ("sessions", "reopened")]

    def records(self, sessions=None, reopened=None):
        for kept, records in (("sessions", sessions), ("reopened", reopened)):
            if records is not None:
                files.write_json(api.home(self.config, f"{kept}.json"), records)


class Book(Case):
    def test_a_start_and_an_end_write_sessions_log(self):
        api.session_started(self.config, record(), T0, job="review")
        api.session_ended(self.config, record(), "Stop from the dashboard", T0 + timedelta(minutes=4))
        self.assertEqual([(line["event"], line["tmux"], line["at"]) for line in self.lines()],
                         [("start", NAME, at()), ("end", NAME, at(4))])
        [row] = api.session_book(self.config)
        self.assertEqual((row["repo"], row["pr"], row["job"], row["head"], row["session"], row["startedAt"],
                          row["endedAt"], row["why"]),
                         ("api", 215, "review", "1a2b3c4d5e", "s-1", at(), at(4), "Stop from the dashboard"))
        self.assertEqual(api.history_path(self.config), os.path.join(self.state, "sessions.log"))

    def test_a_start_says_what_its_starter_says_it_does(self):
        """Its job is its starter's words (bin/sessionjob.py for a review): none given is a fault, not a review."""
        api.session_started(self.config, record(), T0, "private review")
        api.session_started(self.config, record(name="review-web-7"), T0, "conflict pass", ender="a test")
        with self.assertRaises(TypeError):
            api.session_started(self.config, record(), T0)  # type: ignore[call-arg]
        self.assertEqual([(line["job"], line.get("ender")) for line in self.lines()],
                         [("private review", None), ("conflict pass", "a test")])

    def test_a_session_with_no_end_is_live_and_an_end_with_no_start_is_left_out(self):
        api.session_ended(self.config, record(name="review-web-7"), "time limit", T0)
        api.session_started(self.config, record(), T0, job="review")
        self.assertEqual([(row["tmux"], row["endedAt"]) for row in api.session_book(self.config)], [(NAME, None)])

    def test_a_newer_start_in_the_same_window_ends_the_older_one(self):
        api.session_started(self.config, record(), T0, job="review")
        api.session_started(self.config, record(session="s-2"), T0 + timedelta(minutes=40), job="full review")
        older, newer = api.session_book(self.config)
        self.assertEqual((older["endedAt"], older["why"]), (at(40), "replaced by a newer full review"))
        self.assertEqual((newer["session"], newer["endedAt"]), ("s-2", None))

    def test_a_reopened_record_is_known_by_its_own_window(self):
        reopened = record(tmux=NAME + "-2")            # its "name" stays its PR's pass's
        api.session_started(self.config, reopened, T0, job="reopened session")
        api.session_ended(self.config, reopened, "End session from the dashboard", T0)
        self.assertEqual([(row["tmux"], row["why"]) for row in api.session_book(self.config)],
                         [(NAME + "-2", "End session from the dashboard")])

    def test_a_move_keeps_the_session_in_its_channel_s_window(self):
        api.session_started(self.config, record(), T0, job="private review")
        history.write(self.config, {"event": "move", "tmux": NAME, "to": NAME + "-channel"},   # an older version's line
                      T0 + timedelta(minutes=5))
        api.session_ended(self.config, {"tmux": NAME + "-channel"}, "channel closed", T0 + timedelta(minutes=50))
        [row] = api.session_book(self.config)
        self.assertEqual((row["tmux"], row["job"], row["endedAt"], row["why"]),
                         (NAME + "-channel", "private review", at(50), "channel closed"))

    def test_a_move_into_a_name_a_gone_window_left_ends_that_one(self):
        api.session_started(self.config, record(name=NAME + "-channel", session="s-0"), T0, job="channel review")
        api.session_started(self.config, record(), T0 + timedelta(minutes=1), job="private review")
        history.write(self.config, {"event": "move", "tmux": NAME, "to": NAME + "-channel"},   # an older version's line
                      T0 + timedelta(minutes=5))
        older, newer = api.session_book(self.config)
        self.assertEqual((older["endedAt"], older["why"]), (at(5), "replaced by a newer private review"))
        self.assertEqual((newer["tmux"], newer["endedAt"]), (NAME + "-channel", None))
        self.records(sessions={}, reopened={NAME + "-channel": record()})
        self.assertEqual(api.tidy_history(self.config, T0 + timedelta(minutes=6), self.books()), 0,
                         "nothing left open to end at every check")

    def test_none_ends_nothing(self):
        api.session_ended(self.config, None, "replaced", T0)
        self.assertFalse(os.path.exists(os.path.join(self.state, "sessions.log")))

    def test_a_line_that_does_not_parse_is_left_out(self):
        api.session_started(self.config, record(), T0, job="review")
        with open(os.path.join(self.state, "sessions.log"), "a") as log:
            log.write("{not json\n[1, 2]\n" + json.dumps({"event": "start"}) + "\n")
        self.assertEqual(len(api.session_book(self.config)), 1)
        self.assertEqual([line["event"] for line in api.history_lines(self.config)], ["start"])

    def test_why_a_session_died(self):
        self.assertEqual(api.died_words("exited with status 1", "pr-watch"), "died: exit 1")
        self.assertEqual(api.died_words("was stopped by signal kill", "pr-watch"), "died: signal kill")
        self.assertEqual(api.died_words("ended", "pr-watch"), "died")
        self.assertEqual(api.died_words(None, None), "its window is gone")
        self.assertEqual(api.WINDOW_GONE, "its window is gone")

    def test_each_check_ends_what_no_record_holds(self):
        api.session_started(self.config, record(), T0, job="review")
        api.session_started(self.config, record(name="review-api-220", session="s-2"), T0, job="review")
        api.session_started(self.config, record(tmux=NAME + "-2"), T0, job="reopened session")
        self.records(sessions={NAME: record()}, reopened={NAME + "-2.next": record(pending=True)})
        self.assertEqual(api.tidy_history(self.config, T0 + timedelta(minutes=5), self.books()), 1)
        rows = api.session_book(self.config)
        self.assertEqual([(row["tmux"], row["endedAt"], row["why"]) for row in rows],
                         [(NAME, None, ""), ("review-api-220", at(5), api.NO_LONGER_HELD),
                          (NAME + "-2", None, "")])
        self.assertEqual(api.tidy_history(self.config, T0 + timedelta(minutes=6), self.books()), 0, "ended once")
        self.assertEqual(api.NO_LONGER_HELD, "PR Watch no longer held it", "the sheet says \"ended\" before it")

    def test_the_book_spans_the_archive(self):
        day = T0.date()
        api.session_started(self.config, record(), T0 - timedelta(days=1), job="review")
        logs.due(self.state, day, 7)                   # yesterday's lines move to archive/
        api.session_ended(self.config, record(), "time limit", T0)
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": at()}):
            [row] = api.session_book(self.config)
        self.assertEqual((row["startedAt"], row["endedAt"], row["why"]), (at(-24 * 60), at(), "time limit"))

    def test_a_session_its_ender_writes_the_end_of_is_ended_only_once_its_window_is_gone(self):
        api.session_started(self.config, {"tmux": "review-ticket-7", "session": "s-7"}, T0, job="implementing ABC-7",
                            ender="bin/ticketstart.py")
        self.records(sessions={}, reopened={})
        self.assertEqual(api.tidy_history(self.config, T0, self.books(), how=lambda name: ""), 0, "it still runs")
        self.assertEqual(api.tidy_history(self.config, T0, self.books(), how=lambda name: "exited with status 0"), 1)
        [row] = api.session_book(self.config)
        self.assertEqual((row["endedAt"], row["why"]), (at(), "exited with status 0"))


class Found(Case):
    """A private pass's "found" line belongs to the pass of its session (its first start), and its misses count on
    the pass before it."""

    def test_the_found_and_missed_go_on_the_pass_and_on_the_one_before(self):
        api.session_started(self.config, record(session="s-1"), T0, job="private review")
        api.session_started(self.config, record(session="s-2"), T0 + timedelta(minutes=30), job="recheck")
        api.pass_found(self.config, "s-2", "beef", 3, 2, "s-1", T0 + timedelta(minutes=40))
        first, second = api.session_book(self.config)
        self.assertEqual((second["reviewed"], second["found"], second["missed"]), ("beef", 3, 2))
        self.assertEqual(first["missedLater"], 2, "what later passes found that it missed")
        self.assertEqual(list(api.each_pass_once([first, second, dict(first, tmux="x")])), [first, second],
                         "a session reopened later counts once")


if __name__ == "__main__":
    unittest.main()
