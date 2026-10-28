"""Every message to a session goes through one door (bin/reviews/tell.py): a send by messenger once, a timed-out send
never sent again or typed in as well (seen 2026-10-16: an answer arrived three times; 2026-10-27: a message twice),
typed into the window only when the session waits at its prompt and the messenger cannot reach it, and "not reached"
when it is gone. One line in actions.log each. Fake hands (the messenger, the list, the window). Seconds."""
import os
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import messenger, paneinput  # noqa: E402
from reviews import tell  # noqa: E402

SOCKET = "/tmp/cc-socks/84761.sock"
TIMED_OUT = ("failed", f"the send to {SOCKET} timed out")
MARK = "(answer 1a2b)"
PROMPT = "╭─────╮\n│ > │\n╰─────╯\n❯ \n"
QUESTION = "Do you want to proceed?\n❯ 1. Yes\n  2. No\n"


class Hands:
    """tell.Hands as said: `answers` the messenger's (status, notice) of each send in turn; a send in `lands` (its
    number from 1) writes the message into the session's log, as a send that timed out but was delivered;
    `lands_in_pause` writes it while the door waits."""

    def __init__(self, log, answers=(), row=None, lands=(), lands_in_pause=False, window_gone="", screen=PROMPT,
                 typed=paneinput.SENT):
        self.log_path, self.answers, self.lands, self.in_pause = log, list(answers), set(lands), lands_in_pause
        self.listed, self.gone, self.shown, self.typed = row, window_gone, screen, typed
        self.sent, self.paused, self.windows, self.clock = [], [], [], 1000.0

    def send(self, config, target, text):
        self.sent.append((target["session"], text))
        if len(self.sent) in self.lands:
            self.land(text)
        return self.answers.pop(0)

    def land(self, text):
        with open(self.log_path, "a") as out:
            out.write(text + "\n")

    def row(self, session):
        return self.listed

    def log(self, session):
        return self.log_path

    def window_gone(self, window):
        return self.gone

    def screen(self, window):
        return self.shown

    def type_into(self, window, text, log):
        self.windows.append((window, text))
        return self.typed

    def now(self):
        return self.clock

    def pause(self, seconds):
        self.paused.append(seconds)
        self.clock += seconds
        if self.in_pause and self.sent:
            self.land(self.sent[-1][1])


def reachable(**more):
    return dict({"session": "s1", "messaging": True, "socket": SOCKET, "waiting": "", "busy": False}, **more)


class Door(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.config, self.log = {"state_dir": self.folder.name}, os.path.join(self.folder.name, "s1.jsonl")
        open(self.log, "w").close()
        self.record = {"key": "ABC-8", "session": "s1", "name": "ABC-8 · Implementing", "where": "/w",
                       "tmux": "pr-watch+dev-api-ABC-8", "what": "your answer"}

    def tell(self, hands, text=f"the answer {MARK}", mark=MARK):
        return tell.tell(self.config, self.record, text, mark, hands)

    def lines(self):
        path = os.path.join(self.folder.name, "actions.log")
        if not os.path.exists(path):
            return []
        with open(path) as source:
            return source.read().splitlines()

    def test_a_timed_out_send_is_sent_once_and_says_unknown(self):
        hands = Hands(self.log, [TIMED_OUT], reachable())
        self.assertEqual(self.tell(hands), (tell.UNKNOWN, tell.NO_ANSWER))
        self.assertEqual((len(hands.sent), hands.windows), (1, []), "never sent again, never typed in as well")

    def test_the_same_message_asked_again_after_no_answer_is_not_sent_again(self):
        hands = Hands(self.log, [TIMED_OUT], reachable())
        self.tell(hands)
        again = Hands(self.log, [("sent", "")], reachable())
        again.clock = hands.clock + 60                    # a Send pressed again, a next check
        self.assertEqual(self.tell(again), (tell.UNKNOWN, tell.NO_ANSWER))
        self.assertEqual((again.sent, again.windows), ([], []))
        later = Hands(self.log, [("sent", "")], reachable())
        later.clock = hands.clock + tell.UNKNOWN_FOR + 1  # long past: the log never got it, it goes again
        self.assertEqual(self.tell(later), ("sent", ""))

    def test_a_timed_out_send_whose_mark_lands_is_sent(self):
        hands = Hands(self.log, [TIMED_OUT], reachable(), lands_in_pause=True)
        self.assertEqual(self.tell(hands), ("sent", ""))
        self.assertEqual((len(hands.sent), hands.paused, hands.windows), (1, [tell.CHECK_AFTER], []))

    def test_a_mark_already_in_the_log_sends_nothing(self):
        hands = Hands(self.log, [("sent", "")], reachable())
        hands.land(f"the answer {MARK}")
        self.assertEqual(self.tell(hands), ("sent", ""))
        self.assertEqual((hands.sent, hands.windows), ([], []))

    def test_a_session_without_messaging_at_its_prompt_gets_it_typed(self):
        hands = Hands(self.log, [], reachable(messaging=False, socket=""))
        self.assertEqual(self.tell(hands), ("sent", tell.TYPED))
        self.assertEqual((hands.sent, hands.windows), ([], [("pr-watch+dev-api-ABC-8", f"the answer {MARK}")]))

    def test_a_session_held_by_a_question_is_not_typed_into(self):
        hands = Hands(self.log, [], reachable(messaging=False, socket="", waiting="permission prompt"), screen=QUESTION)
        status, notice = self.tell(hands)
        self.assertEqual((status, hands.windows), ("failed", []), "the keys would answer the question")
        self.assertIn("no prompt", notice)

    def test_a_question_dialog_is_not_typed_into_when_the_list_does_not_say_it_waits(self):
        hands = Hands(self.log, [], reachable(messaging=False, socket=""), screen=QUESTION)
        self.assertEqual(self.tell(hands)[0], "failed")
        self.assertEqual(hands.windows, [], "an older Claude Code's file has no waiting; \"❯ 1. Yes\" is not an empty prompt")

    def test_a_gone_session_is_not_reached(self):
        hands = Hands(self.log, [], None)
        self.assertEqual(self.tell(hands), (messenger.UNREACHED, tell.GONE))
        self.assertEqual((hands.sent, hands.windows), ([], []))

    def test_a_send_that_fails_is_typed_once(self):
        hands = Hands(self.log, [("failed", "Claude Code is not installed")], reachable())
        self.assertEqual(self.tell(hands), ("sent", tell.TYPED))
        self.assertEqual((len(hands.sent), len(hands.windows)), (1, 1))

    def test_a_send_that_fails_but_whose_mark_is_in_the_log_is_sent_and_typed_nowhere(self):
        hands = Hands(self.log, [("failed", "the socket closed")], reachable(), lands={1})
        self.assertEqual(self.tell(hands), ("sent", ""))
        self.assertEqual((len(hands.sent), hands.windows), (1, []), "it arrived: nothing is typed")
        self.assertIn("by messenger, sent", self.lines()[0])

    def test_a_lost_message_keeps_the_messengers_notice_in_the_action_line(self):
        hands = Hands(self.log, [("failed", "the socket closed")], reachable(), typed=paneinput.NOT_SENT)
        self.assertEqual(self.tell(hands)[0], "failed")
        self.assertIn("the socket closed", self.lines()[0])

    def test_a_send_that_fails_to_a_window_not_at_its_prompt_says_so(self):
        hands = Hands(self.log, [("failed", "Claude Code is not installed")], reachable(), screen="working...\n")
        status, _ = self.tell(hands)
        self.assertEqual((status, hands.windows), ("failed", []))

    def test_a_window_that_ended_is_not_reached(self):
        hands = Hands(self.log, [], reachable(messaging=False, socket=""), window_gone="exited with status 1")
        self.assertEqual(self.tell(hands), (messenger.UNREACHED, tell.GONE))

    def test_a_typed_message_that_does_not_go_is_lost(self):
        hands = Hands(self.log, [], reachable(messaging=False, socket=""), typed=paneinput.NOT_SENT)
        status, notice = self.tell(hands)
        self.assertEqual(status, "failed")
        self.assertIn("paste your answer there", notice)

    def test_no_mark_gets_the_hash_of_the_text_and_carries_it(self):
        hands = Hands(self.log, [("sent", "")], reachable())
        self.assertEqual(tell.tell(self.config, self.record, "Build it.", "", hands), ("sent", ""))
        text = hands.sent[0][1]
        self.assertRegex(text, r"^Build it\.\n\n\(message [0-9a-f]{8}\)$")

    def test_each_message_logs_one_line(self):
        hands = Hands(self.log, [TIMED_OUT], reachable())
        self.tell(hands)
        self.assertEqual(len(self.lines()), 1)
        self.assertIn(f"ABC-8: your answer to ABC-8 · Implementing {MARK}: by messenger, {tell.UNKNOWN}",
                      self.lines()[0])
        typed = Hands(self.log, [], reachable(messaging=False, socket=""))
        self.tell(typed, "another (answer 9z)", "(answer 9z)")
        self.assertEqual(len(self.lines()), 2)
        self.assertIn("by typing, sent", self.lines()[1])


if __name__ == "__main__":
    unittest.main()
