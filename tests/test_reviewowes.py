"""A review's window never closes while it owes your session an answer; one that closed anyway is reopened
(bin/reviewowes.py). The maintainer (2026-10-08), on a PR whose review window closed after its 30 min with your
session's answer owed: "I see yellow and red, and I don't see anybody fixing it". No sandbox: a temporary state folder,
tmux's answers given, the clock fixed."""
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
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
sys.path.insert(0, TESTS)
from core import tmux  # noqa: E402
import answerclock  # noqa: E402
import background  # noqa: E402
import launches  # noqa: E402
import prwatch  # noqa: E402
import reviewowes  # noqa: E402
from reviews import rogue  # noqa: E402
import reviewstop  # noqa: E402
from myprs import api as myprs  # noqa: E402
import selfreview  # noqa: E402
from reviews import api as reviews  # noqa: E402
import sessionsheet  # noqa: E402
import threadcarry  # noqa: E402
import test_sessionend as sessionend_tests  # noqa: E402  (the module, not its classes: their tests run there only)
from thread import api as thread  # noqa: E402

NAME, REOPENED = sessionend_tests.NAME, sessionend_tests.NAME + reviews.REOPENED
ASKED = "Agreed, fixed locally and staged: can you read it?"
OVER = ("api PR 215: private review session ended: its 30 min open for questions are over "
        "(tmux pr-watch-api-215)")


def stamp(text):
    return prwatch.parse_stamp(text)


class Owes(sessionend_tests.Finished):
    """api #215's private review ended its pass at 10:00; your session asked about f1 at 09:45, in the window of the
    review before it (typed in: given), and f1 is open."""

    def ask(self, at="2026-10-04T09:45:00Z"):
        thread.say(self.state, "api", 215, thread.YOU, thread.REVIEW, ["f1"], ASKED, stamp(at))
        thread.given(self.state, "api", 215, thread.REVIEW, len(thread.of(self.state, "api", 215)["log"]))

    def answer(self, at):
        thread.say(self.state, "api", 215, thread.REVIEW, thread.YOU, ["f1"], "read it: f1 fixed locally", stamp(at))

    def test_a_window_that_owes_your_session_an_answer_stays_past_its_time_and_closes_once_answered(self):
        self.review("")
        self.ask()
        self.assertEqual(self.turn(), [sessionend_tests.STAYS])
        self.assertEqual(self.turn("2026-10-04T10:31:00Z"), [], "its 30 min are over, but it owes an answer")
        self.assertEqual(self.turn("2026-10-04T12:00:00Z"), [], "2 h later still")
        self.assertEqual(self.windows, {NAME})
        self.answer("2026-10-04T12:01:00Z")
        self.assertEqual(self.turn("2026-10-04T12:02:00Z"), [OVER], "answered: its time is long over")
        self.assertEqual(self.windows, set())

    def test_a_finding_marked_owes_nothing_more(self):
        self.review("")
        self.ask()
        self.turn()
        self.assertEqual(self.turn("2026-10-04T10:31:00Z"), [])
        self.review("done")
        self.assertEqual(self.turn("2026-10-04T10:32:00Z"), [sessionend_tests.ENDED_MARKED])

    def test_a_reopened_window_that_owes_stays_past_its_time_and_closes_once_answered(self):
        self.review("")
        self.sessions({})                                 # its pass's window closed
        self.server.windows.clear()
        self.server.up(REOPENED)
        prwatch.write_json(background.home(self.config, "reopened.json"), {REOPENED: {
            "session": "s-1", "name": NAME, "repo": "api", "pr": 215, "private": True, "tmux": REOPENED,
            "openedAt": "2026-10-04T10:00:00Z", "lastInput": "2026-10-04T10:00:00Z"}})
        self.ask("2026-10-04T10:00:00Z")
        with mock.patch.object(threadcarry, "due", return_value=[]):
            self.assertEqual(background.settle_reopened(self.config, stamp("2026-10-04T10:31:00Z")), [])
            self.assertEqual(self.windows, {REOPENED}, "its 30 min are over, but it owes an answer")
            self.answer("2026-10-04T10:40:00Z")
            said = background.settle_reopened(self.config, stamp("2026-10-04T10:41:00Z"))
        self.assertEqual(said, [("api PR 215: reopened review session closed (tmux pr-watch-api-215-reopened)", None)])
        self.assertEqual(self.windows, set())

    def reopen_window(self):
        """api #215's pass window closed, its session reopened (a private review, f1 open); a failing-check pass waits."""
        self.review("")
        self.sessions({})
        self.server.windows.clear()
        self.server.up(REOPENED)
        prwatch.write_json(background.home(self.config, "reopened.json"), {REOPENED: {
            "session": "s-1", "name": NAME, "repo": "api", "pr": 215, "private": True, "tmux": REOPENED,
            "openedAt": "2026-10-04T10:00:00Z", "lastInput": "2026-10-04T10:00:00Z"}})
        prwatch.write_json(background.home(self.config, "queue.json"), [
            {"repo": "api", "pr": 215, "why": "auto", "at": "2026-10-04T10:00:00Z", "checks": {"head": "abc1234"}}])

    def test_a_reopened_idle_window_closes_when_a_short_pass_waits(self):
        self.reopen_window()
        with mock.patch.object(threadcarry, "due", return_value=[]):
            said = background.settle_reopened(self.config, stamp("2026-10-04T10:05:00Z"))
        self.assertEqual(said, [("api PR 215: reopened review session closed: a failing-check pass waits (nothing "
                                 "asked) (tmux pr-watch-api-215-reopened)", None)])
        self.assertEqual(self.windows, set())

    def test_a_reopened_window_with_its_pass_s_end_copied_closes_when_a_short_pass_waits(self):
        """reopen() copies the old pass's startedAt and passEndedAt: your message that reopened it is not a new one."""
        self.reopen_window()
        path = background.home(self.config, "reopened.json")
        records = background.load(path, {})
        records[REOPENED].update({"startedAt": "2026-10-04T09:50:00Z", "passEndedAt": "2026-10-04T10:00:00Z"})
        prwatch.write_json(path, records)
        thread.say(self.state, "api", 215, thread.YOU, thread.REVIEW, ["f1"], "why?", stamp("2026-10-04T10:00:30Z"))
        thread.say(self.state, "api", 215, thread.REVIEW, thread.YOU, ["f1"], "because", stamp("2026-10-04T10:00:40Z"))
        with mock.patch.object(threadcarry, "due", return_value=[]):
            said = background.settle_reopened(self.config, stamp("2026-10-04T10:05:00Z"))
        self.assertEqual(len(said), 1)
        self.assertEqual(self.windows, set())

    def test_a_reopened_window_that_owes_stays_when_a_short_pass_waits(self):
        self.reopen_window()
        self.ask("2026-10-04T10:00:00Z")
        with mock.patch.object(threadcarry, "due", return_value=[]):
            self.assertEqual(background.settle_reopened(self.config, stamp("2026-10-04T10:05:00Z")), [])
        self.assertEqual(self.windows, {REOPENED})

    def start(self, **entry):
        """api #215's next private pass started as session s-2: the prompt it got."""
        args = launches.new_session(self.config, self.config["repos"][0], dict({"pr": 215, "private": True}, **entry),
                                    self.state, stamp(sessionend_tests.NEXT_TURN), "s-2",
                                    os.path.join(self.state, "bin"))
        return args[args.index(launches.CLAUDE) + 1]

    def test_a_description_pass_started_with_one_owed_lists_it_in_its_start_lines(self):
        """The incident: your session's answer was typed into the review's window, then a pass on the edited
        description started there and never saw it."""
        self.review("")
        self.ask()
        prompt = self.start(**{myprs.TEXT_ONLY: True})
        self.assertIn("Before you start the pass, answer what a window of this review that closed owes your session:",
                      prompt)
        self.assertIn(ASKED, prompt)
        self.assertIn("threadreply.py api 215 <id>", prompt, "how it answers")
        self.assertLess(prompt.index("Check the title and description of your own PR 215"), prompt.index(ASKED),
                        "a description pass: its own lines, then the question")
        self.answer("2026-10-04T10:05:00Z")
        self.assertNotIn(ASKED, self.start(**{myprs.TEXT_ONLY: True}), "answered: nothing to carry")

    def reopened(self, **more):
        """The PR's reopened window runs, opened at 09:46."""
        self.server.up(REOPENED)
        prwatch.write_json(background.home(self.config, "reopened.json"), {REOPENED: dict({
            "session": "s-1", "name": NAME, "repo": "api", "pr": 215, "private": True, "tmux": REOPENED,
            "openedAt": "2026-10-04T09:46:00Z", "lastInput": "2026-10-04T09:46:00Z"}, **more)})

    def test_a_pass_leaves_a_question_to_the_reopened_window_opened_with_it(self):
        self.review("")
        self.ask()                                        # 09:45
        self.reopened(thread=True)                        # reopened at 09:46 to answer it
        self.assertNotIn(ASKED, self.start(**{myprs.TEXT_ONLY: True}), "it answers there: not twice")
        self.reopened()                                   # Open terminal at 09:46: nothing given to it
        self.assertIn(ASKED, self.start(**{myprs.TEXT_ONLY: True}), "a window only opened answers nothing")
        self.server.windows.pop(REOPENED)
        self.assertIn(ASKED, self.start(**{myprs.TEXT_ONLY: True}), "once it is gone, the pass answers it")

    def test_a_window_held_for_an_answer_is_no_rogue_and_ending_it_is_your_choice(self):
        self.review("")
        self.ask()
        self.turn()
        self.assertFalse(rogue.overdue(reviewstop, self.config, self.sessions()[NAME], stamp("2026-10-04T12:00:00Z")),
                         "held: it owes an answer")
        self.assertEqual(background.end(self.config, "api", 215), (True, "api #215: session closed"))
        self.assertEqual(reviewowes.unheard(self.config, "api", 215, thread.of(self.state, "api", 215),
                                            stamp("2026-10-04T12:01:00Z")), [], "not reopened for what it owed then")
        self.assertEqual(reviewowes.owed(self.config, "api", 215), {}, "nor is another window held for it")

    def said(self):
        """What the PR's card (background.listing()) and its Sessions row say of its window's end."""
        with mock.patch.object(background, "active", return_value=(True, None)), \
                mock.patch.object(prwatch, "live_claims", return_value={}):
            card = background.listing(self.config)["sessions"]["api#215"]
        [row] = sessionsheet.rows_of(self.config, stamp(sessionend_tests.NEXT_TURN), None)
        return (card["closesAt"], card.get("owes", False)), (row["state"], row["until"], row["owes"])

    def test_a_held_window_names_no_past_time_on_its_card_or_its_sessions_row(self):
        """The bug: at 12:00 its card said "review done · open for questions until 10:30" while it stayed for the
        answer it owed."""
        self.review("")
        reviews.session_started(self.config, self.sessions()[NAME], stamp(sessionend_tests.STARTED), "private review")
        self.assertEqual(self.said(),
                         (("2026-10-04T10:30:00Z", False), ("open", "2026-10-04T10:30:00Z", False)),
                         "it owes nothing: its 30 min from its pass's end")
        self.ask()
        self.assertEqual(self.said(), ((None, True), ("open", None, True)),
                         "it owes an answer: no time, it stays until it answers")
        self.answer("2026-10-04T12:01:00Z")
        self.assertEqual(self.said()[0], ("2026-10-04T10:30:00Z", False), "answered: its time")

    def test_a_held_window_s_time_counts_from_your_session_s_last_message_as_its_close_does(self):
        """Your session wrote to it at 10:10, after its pass: it stays until 10:40 (close_why()), and says so."""
        self.review("")
        self.ask("2026-10-04T10:10:00Z")
        self.answer("2026-10-04T10:12:00Z")
        reviews.session_started(self.config, self.sessions()[NAME], stamp(sessionend_tests.STARTED), "private review")
        self.assertEqual(self.said(), (("2026-10-04T10:40:00Z", False), ("open", "2026-10-04T10:40:00Z", False)))
        self.assertEqual(self.turn("2026-10-04T10:39:00Z"), [sessionend_tests.STAYS], "open until 10:40")
        self.assertEqual(self.turn("2026-10-04T10:40:00Z"), [OVER])

    def test_a_reopened_window_that_owes_says_no_time_on_its_sessions_row(self):
        self.review("")
        self.sessions({})                                 # its pass's window closed
        self.reopened(lastInput="2026-10-04T10:00:00Z")
        reopened = background.load(background.home(self.config, "reopened.json"), {})[REOPENED]
        reviews.session_started(self.config, reopened, stamp("2026-10-04T09:46:00Z"), "review answering your session")
        [row] = sessionsheet.rows_of(self.config, stamp("2026-10-04T10:05:00Z"), None)
        self.assertEqual((row["state"], row["until"], row["owes"]), ("open", "2026-10-04T10:30:00Z", False))
        self.ask()
        [row] = sessionsheet.rows_of(self.config, stamp("2026-10-04T12:00:00Z"), None)
        self.assertEqual((row["state"], row["until"], row["owes"]), ("open", None, True))


class Reopens(unittest.TestCase):
    """api #199's review window ended (Claude Code quit, the Mac slept) after your session's question about f1 was
    typed into it."""

    T0 = stamp("2026-10-06T09:00:00Z")
    OWN = "pr-watch-api-199"

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(background.home(self.config))
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)))
        self.record("")
        self.up, self.reopened = set(), []
        for patch in (mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")}),
                      mock.patch.object(tmux, "alive", side_effect=lambda name: name in self.up),
                      mock.patch.object(background, "reopen", side_effect=self.reopen),
                      mock.patch.object(answerclock, "due", return_value=[])):   # no nudge: a message of its own
            patch.start()
            self.addCleanup(patch.stop)
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "why does it leak?",
                   self.T0, who="API-12")
        thread.given(self.config["state_dir"], "api", 199, thread.REVIEW, 1)   # typed into its window

    def record(self, mark):
        """api #199's private review: f1, open ("") or marked."""
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), {
            "head": "1" * 40, "branch": "feature/retry", "findings": [{"id": "f1", "file": "src/db.py", "line": 9,
                                                                       "problem": "The connection leaks.", "fix": "",
                                                                       "mark": mark}]})

    def window(self, **record):
        """The PR's own window runs with this record (a finished pass's, or a conflict pass's); none when empty."""
        self.up.clear()
        if record:
            self.up.add(self.OWN)
        background.save_sessions(self.config, {self.OWN: dict(record, name=self.OWN, repo="api", pr=199,
                                                               startedAt="2026-10-06T08:30:00Z")} if record else {})

    def reopen(self, config, repo_name, number, now=None, first=None):
        self.reopened.append(first)
        return self.OWN + reviews.REOPENED

    def turn(self, minutes):
        """The threads' turn `minutes` after the question, and the runs it started: the reopens so far."""
        at, started = self.T0 + timedelta(minutes=minutes), []
        look = lambda folder: (None, "")                  # noqa: E731
        threadcarry.due(self.config, at, start=lambda *pr: started.append(pr), found=[], look=look,
                        start_dev=lambda *pr: None)
        for repo_name, number in started:
            threadcarry.run(self.config, repo_name, number, at, send=lambda *args: ("sent", ""), found=[], look=look)
        return len(self.reopened)

    def test_an_ended_window_with_one_owed_is_reopened_at_the_next_check_with_that_message(self):
        self.window(session="s-1", private=True, passEndedAt="2026-10-06T08:50:00Z")
        self.assertEqual(self.turn(1), 0, "its window still runs: it has the question")
        self.window()
        self.assertEqual(self.turn(2), 1, "never left for your session's next message")
        self.assertIn("why does it leak?", self.reopened[0])
        self.assertIn("threadreply.py api 199 <id>", self.reopened[0], "how it answers")
        self.assertEqual(self.turn(3), 1, "once")
        self.assertEqual(self.turn(11), 1, "a session that died again: not every minute")
        self.assertEqual(self.turn(13), 2, "after 10 min, again")
        thread.say(self.config["state_dir"], "api", 199, thread.REVIEW, thread.YOU, ["f1"], "it closes in finally",
                   self.T0 + timedelta(minutes=14))
        self.assertEqual(self.turn(30), 2, "answered: nothing owed")

    def test_a_conflict_pass_in_the_prs_window_is_no_window_of_the_review(self):
        self.window(session="s-conflict", conflict={"files": ["a.py"]})
        self.assertEqual(self.turn(2), 1)

    def test_a_question_on_a_finding_marked_is_not_reopened_for(self):
        self.record("done")
        self.assertEqual(self.turn(2), 0)

    def test_a_window_you_ended_is_not_reopened_for_what_it_owed_then_but_one_an_update_or_quit_ended_is(self):
        reviewowes.left(self.config, "api", 199, "the dashboard", self.T0 + timedelta(minutes=1))
        self.assertEqual(self.turn(2), 0, "End session: your choice")
        thread.ended_by_you(self.config["state_dir"], "api", 199, self.T0 - timedelta(minutes=1))   # before it
        for by in ("Update", "Quit"):
            reviewowes.left(self.config, "api", 199, by, self.T0 + timedelta(minutes=3))
        self.assertEqual(self.turn(4), 1, "an Update or the app's Quit is no choice of yours")


if __name__ == "__main__":
    unittest.main()
