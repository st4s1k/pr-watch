"""Your answer on My tickets reaches PR Watch's live session on the ticket, once (the one door, bin/reviews/tell.py,
through bin/tickets/answer.py). Seen 2026-10-16: the page said "the send to /tmp/cc-socks/84761.sock timed out" while
the session was alive, its prompt hook stalled; the answer arrived later, and the maintainer's next presses sent it
again, three times from three senders. Now a send with no answer is sent once and its mark found in the session's log
means it got it: nothing goes again. Fake hands (the messenger, the list, the window); the tickets plugin's test kit.
Seconds."""
import os
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, paneinput  # noqa: E402
from reviews import api as reviews  # noqa: E402
from reviews.tests.test_tell import Hands, TIMED_OUT, reachable  # noqa: E402
import ticketstart  # noqa: E402
from tickets import answer, card, starts, work  # noqa: E402
from tickets.tests.startfixtures import FakeActs, Setup, row  # noqa: E402

QUESTION = "Which helm charts: ours only, or the shared ones too?"


class Answer(Setup):
    """The card's Send, through the one door."""

    def started(self, kit):
        files.write_json(starts.path(self.state), {"ABC-8": {
            "key": "ABC-8", "repo": "api", "state": "started", "session": "s1", "name": "ABC-8 · Implementing",
            "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}})
        files.write_json(os.path.join(work.folder(self.state, "ABC-8"), work.RECORD), {})
        work.ask(self.state, "ABC-8", QUESTION, kit.clock())

    def sender(self, hands):
        acts = FakeActs()
        acts.tell = lambda config, record, text, once="": reviews.tell(config, record, text, once, hands)
        return acts

    def test_the_same_answer_pressed_three_times_reaches_the_session_once(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        log = os.path.join(self.state, "s1.jsonl")
        hands = Hands(log, [TIMED_OUT] * 6, reachable(), lands={1})     # every send times out; the first one lands
        acts, text = self.sender(hands), "Do what the helm charts need, keep the ticket on its owner"
        for _ in range(3):
            answer.answer(kit, self.state, acts, "ABC-8", text)
        self.assertEqual(len(hands.sent), 1, "sent once")
        self.assertEqual(work.record(self.state, "ABC-8")["answer"], text, "it got it: the card says so")
        self.assertIn(answer.mark("ABC-8", QUESTION, text), hands.sent[0][1], "the message carries its mark")

    def test_the_typed_answer_stays_in_the_box_until_it_arrives(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        hands = Hands(os.path.join(self.state, "s1.jsonl"), [("failed", "the messenger did not start")], reachable(),
                      typed=paneinput.NOT_SENT)
        status, said = answer.answer(kit, self.state, self.sender(hands), "ABC-8", "Ours only")
        self.assertEqual(status, 409)
        self.assertIn("paste your answer there: it stays in the box", said["message"])
        self.assertEqual(card.question(work.record(self.state, "ABC-8")),
                         {"text": QUESTION, "answer": None, "unsent": "Ours only"}, "after a reload too")
        hands = Hands(os.path.join(self.state, "s1.jsonl"), [("sent", "")], reachable())
        self.assertEqual(answer.answer(kit, self.state, self.sender(hands), "ABC-8", "Ours only")[0], 200)
        self.assertNotIn("unsent", work.record(self.state, "ABC-8"), "arrived: the box goes")
        work.ask(self.state, "ABC-8", "And the shared ones?", kit.clock())
        self.assertNotIn("unsent", card.question(work.record(self.state, "ABC-8")), "a new question, a new box")


class Report(unittest.TestCase):
    """What the answer's door did not settle is in Errors, once for the session and message."""

    def test_a_send_with_no_answer_is_in_errors_and_a_gone_session_is_not(self):
        with tempfile.TemporaryDirectory() as folder:
            config, record = {"state_dir": folder}, {"key": "ABC-8", "session": "s1"}
            with mock.patch.object(reviews, "tell", lambda *args: (reviews.UNKNOWN, "no answer in time")):
                ticketstart.Acts().tell(config, record, "Build it.")
            with mock.patch.object(reviews, "tell", lambda *args: ("not reached", "gone")):
                self.assertEqual(ticketstart.Acts().tell(config, record, "Build it."), ("not reached", "gone"))
            with open(os.path.join(folder, "errors.log")) as source:
                lines = source.read().splitlines()
        self.assertEqual(len(lines), 1)
        self.assertIn("ABC-8: a message did not go to PR Watch's session for sure: no answer in time", lines[0])


if __name__ == "__main__":
    unittest.main()
