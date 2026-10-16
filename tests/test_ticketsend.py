"""Your answer on My tickets reaches PR Watch's live session on the ticket, once (bin/ticketsend.py, through
bin/tickets/answer.py). Seen 2026-10-16: the page said "the send to /tmp/cc-socks/84761.sock timed out" while the
session was alive, its prompt hook stalled; the answer arrived later, and the maintainer's next presses sent it again,
three times from three senders. A send that fails is tried again, then typed into its window; a session with no
process is gone, in words that say what to do; the session's log holding the answer's mark means it got it: nothing
goes again. Fake hands (the messenger, the window, the clock); the tickets plugin's test kit. Seconds."""
import os
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, messenger, paneinput  # noqa: E402
from tickets import answer, card, starts, work  # noqa: E402
from tickets.tests.startfixtures import FakeActs, Setup, row  # noqa: E402
import ticketsend  # noqa: E402

QUESTION = "Which helm charts: ours only, or the shared ones too?"
SOCKET = "/tmp/cc-socks/84761.sock"
TIMED_OUT = ("failed", f"the send to {SOCKET} timed out")


class Hands:
    """ticketsend.Hands as said: `answers` the messenger's (status, notice) of each send in turn; a send in `lands`
    (its number from 1) writes the message into the session's log, as a send that timed out but was delivered."""

    def __init__(self, log, answers, lands=(), window_gone="", typed=paneinput.SENT):
        self.log_path, self.answers, self.lands = log, list(answers), set(lands)
        self.gone, self.typed, self.sent, self.paused, self.windows, self.now = window_gone, typed, [], [], [], 0.0

    def send(self, config, target, text):
        self.sent.append((target["session"], text))
        self.now += 45                                    # each send waits
        if len(self.sent) in self.lands:
            with open(self.log_path, "a") as out:
                out.write(text + "\n")
        return self.answers.pop(0)

    def socket(self, target):
        return SOCKET

    def log(self, session):
        return self.log_path

    def window_gone(self, window):
        return self.gone

    def type_into(self, window, text, log):
        self.windows.append((window, text))
        return self.typed

    def pause(self, seconds):
        self.paused.append(seconds)

    def clock(self):
        return self.now


class Tell(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.config, self.log = {"state_dir": self.folder.name}, os.path.join(self.folder.name, "s1.jsonl")
        open(self.log, "w").close()
        self.record = {"key": "ABC-8", "session": "s1", "name": "ABC-8 · Implementing", "where": "/w",
                       "tmux": "pr-watch+dev-api-ABC-8"}

    def tell(self, hands, text="the answer (answer 1a2b)", once="(answer 1a2b)"):
        return ticketsend.tell(self.config, self.record, text, once, hands)

    def errors(self):
        path = os.path.join(self.folder.name, "errors.log")
        if not os.path.exists(path):
            return ""
        with open(path) as source:
            return source.read()

    def test_a_socket_that_answers_slowly_gets_the_answer_on_the_retry(self):
        hands = Hands(self.log, [TIMED_OUT, ("sent", "")])
        self.assertEqual(self.tell(hands), ("sent", ""))
        self.assertEqual((len(hands.sent), hands.paused, hands.windows), (2, [ticketsend.RETRY_AFTER], []))
        self.assertIn(f"ABC-8: your answer did not go to PR Watch's session: the send to {SOCKET} failed after 45 s",
                      self.errors(), "each failed send, with the socket and the wait")

    def test_a_socket_that_never_answers_falls_back_to_the_window(self):
        hands = Hands(self.log, [TIMED_OUT, TIMED_OUT])
        self.assertEqual(self.tell(hands), ("sent", ticketsend.TYPED))
        self.assertEqual(hands.windows, [("pr-watch+dev-api-ABC-8", "the answer (answer 1a2b)")])
        hands = Hands(self.log, [TIMED_OUT, TIMED_OUT], typed=paneinput.NOT_SENT)
        status, notice = self.tell(hands)
        self.assertEqual(status, "failed")
        self.assertIn("Open terminal on its card and paste your answer there", notice, "what to do")

    def test_a_dead_pid_says_the_session_is_gone_and_tries_nothing_else(self):
        hands = Hands(self.log, [(messenger.UNREACHED, messenger.GONE)])
        self.assertEqual(self.tell(hands), (messenger.UNREACHED, ticketsend.GONE))
        self.assertEqual((len(hands.sent), hands.paused, hands.windows), (1, [], []))
        self.assertIn("press Resume on its row and send your answer again", ticketsend.GONE)
        hands = Hands(self.log, [TIMED_OUT, TIMED_OUT], window_gone="exited with status 1")
        self.assertEqual(self.tell(hands), (messenger.UNREACHED, ticketsend.GONE), "its window ended too")

    def test_a_send_that_timed_out_but_was_delivered_is_not_sent_again(self):
        hands = Hands(self.log, [TIMED_OUT, ("sent", "")], lands={1})
        self.assertEqual(self.tell(hands), ("sent", ""))
        self.assertEqual(len(hands.sent), 1, "its log holds the mark")
        again = Hands(self.log, [("sent", "")])
        self.assertEqual(self.tell(again), ("sent", ""))
        self.assertEqual(again.sent, [], "the same answer pressed again: recognised, not resent")

    def test_another_message_goes_by_one_send_as_before(self):
        hands = Hands(self.log, [TIMED_OUT])
        self.assertEqual(self.tell(hands, "PR Watch: Build it.", once=""), TIMED_OUT)
        self.assertEqual((len(hands.sent), hands.windows), (1, []))


class Answer(Setup):
    """The card's Send, through ticketsend."""

    def started(self, kit):
        files.write_json(starts.path(self.state), {"ABC-8": {
            "key": "ABC-8", "repo": "api", "state": "started", "session": "s1", "name": "ABC-8 · Implementing",
            "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}})
        files.write_json(os.path.join(work.folder(self.state, "ABC-8"), work.RECORD), {})
        work.ask(self.state, "ABC-8", QUESTION, kit.clock())

    def sender(self, hands):
        acts = FakeActs()
        acts.tell = lambda config, record, text, once="": ticketsend.tell(config, record, text, once, hands)
        return acts

    def test_the_same_answer_pressed_three_times_reaches_the_session_once(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        log = os.path.join(self.state, "s1.jsonl")
        hands = Hands(log, [TIMED_OUT] * 6, lands={1})     # every send times out; the first one lands
        acts, text = self.sender(hands), "Do what the helm charts need, keep the ticket on its owner"
        for _ in range(3):
            answer.answer(kit, self.state, acts, "ABC-8", text)
        self.assertEqual(len(hands.sent), 1, "sent once")
        self.assertEqual(work.record(self.state, "ABC-8")["answer"], text, "it got it: the card says so")
        self.assertIn(answer.mark("ABC-8", QUESTION, text), hands.sent[0][1], "the message carries its mark")

    def test_the_typed_answer_stays_in_the_box_until_it_arrives(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        hands = Hands(os.path.join(self.state, "s1.jsonl"), [TIMED_OUT, TIMED_OUT], typed=paneinput.NOT_SENT)
        status, said = answer.answer(kit, self.state, self.sender(hands), "ABC-8", "Ours only")
        self.assertEqual(status, 409)
        self.assertIn("paste your answer there: it stays in the box", said["message"])
        self.assertEqual(card.question(work.record(self.state, "ABC-8")),
                         {"text": QUESTION, "answer": None, "unsent": "Ours only"}, "after a reload too")
        hands = Hands(os.path.join(self.state, "s1.jsonl"), [("sent", "")])
        self.assertEqual(answer.answer(kit, self.state, self.sender(hands), "ABC-8", "Ours only")[0], 200)
        self.assertNotIn("unsent", work.record(self.state, "ABC-8"), "arrived: the box goes")
        work.ask(self.state, "ABC-8", "And the shared ones?", kit.clock())
        self.assertNotIn("unsent", card.question(work.record(self.state, "ABC-8")), "a new question, a new box")


if __name__ == "__main__":
    unittest.main()
