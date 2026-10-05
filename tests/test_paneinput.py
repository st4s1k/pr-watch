"""What a Claude Code window's input line holds (bin/paneinput.py), read from its screen as tmux captures it: the join
line pr-watch pastes is sent only once that line no longer holds it. Seen 2026-10-05: `❯ [Pasted text #1][Pasted text
#2 +1 lines]` half an hour after the card said the review joined. Plain functions: no sandbox, no tmux."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import channel  # noqa: E402
import channeljoin  # noqa: E402
import channeltalk  # noqa: E402
import paneinput  # noqa: E402

JOIN = "/open-channel join api-199 review · You are the review of api #199: answer questions about your findings"
RULE = "─" * 40


class InputLine(unittest.TestCase):

    def test_the_last_prompt_line_is_the_input_and_a_paste_mark_or_the_first_words_hold_the_text(self):
        stuck = f"● Done.\n\n{RULE}\n❯ [Pasted text #1][Pasted text #2 +1 lines]\n{RULE}\n  ? for shortcuts\n"
        self.assertEqual(paneinput.input_line(stuck), "[Pasted text #1][Pasted text #2 +1 lines]")
        self.assertTrue(paneinput.holds(paneinput.input_line(stuck), JOIN))
        typed = f"{RULE}\n❯ {JOIN[:60]}\n{RULE}\n"
        self.assertTrue(paneinput.holds(paneinput.input_line(typed), JOIN), "a short paste shows as its own words")
        boxed = "╭──────╮\n│ > [Pasted text #1]   │\n╰──────╯\n"
        self.assertEqual(paneinput.input_line(boxed), "[Pasted text #1]", "an older Claude Code draws a box")

    def test_an_empty_input_or_another_text_is_sent_and_no_prompt_tells_nothing(self):
        empty = f"> a quote in the answer\n{RULE}\n❯ \n{RULE}\n"
        self.assertEqual(paneinput.input_line(empty), "", "the input box is the lowest prompt on the screen")
        self.assertFalse(paneinput.holds("", JOIN))
        self.assertFalse(paneinput.holds('Try "how does the retry work"', JOIN), "a hint in an empty input")
        self.assertIsNone(paneinput.input_line("Pane is dead (status 0)\n"))

    def test_sent_also_when_the_sessions_log_got_it_with_no_prompt_on_the_screen(self):
        log = os.path.join(TESTS, "test_paneinput.py")                 # this file holds the join's words
        with mock.patch.object(paneinput, "screen", return_value="Claude Code is starting…\n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", JOIN, log, os.path.getsize(log)))
            self.assertTrue(paneinput.sent("pr-watch-api-199", JOIN, log, 0))
            self.assertFalse(paneinput.sent("pr-watch-api-199", JOIN))
        with mock.patch.object(paneinput, "screen", return_value="❯ [Pasted text #1]\n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", JOIN))

    def test_a_log_kept_before_the_paste_decides_and_the_screen_then_does_not(self):
        """An input emptied by Ctrl-C or Esc sent nothing; the end of a pass still written to the log is not the join:
        with the session's log known, only the join in it after the paste says sent."""
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        log = os.path.join(folder, "5e55.jsonl")
        with open(log, "w") as out:
            out.write('{"type": "user", "message": "join api-199 review earlier"}\n')
        before = os.path.getsize(log)
        with mock.patch.object(paneinput, "screen", return_value="❯ \n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", JOIN, log, before, look=False))
            with open(log, "a") as out:
                out.write('{"type": "assistant", "message": "The pass is done."}\n')
            self.assertFalse(paneinput.sent("pr-watch-api-199", JOIN, log, before, look=False), "not the join")
            self.assertTrue(paneinput.sent("pr-watch-api-199", JOIN, log, before), "the screen, when it counts")
            with open(log, "a") as out:
                out.write('{"type": "user", "message": "<command-name>/open-channel</command-name>\\n'
                          '<command-args>join api-199 review · You are the review</command-args>"}\n')
            self.assertTrue(paneinput.sent("pr-watch-api-199", JOIN, log, before, look=False))


class JoinWords(unittest.TestCase):
    """What actions.log and the channel say of a join whose line sits in the review's window, never sent."""

    TOLD = "the review was not told to join: Open terminal and press Enter"

    def test_the_log_never_says_joined_for_a_join_not_sent(self):
        self.assertEqual(channeljoin.said(channel.NOT_SENT, "pr-watch-api-199-channel", self.TOLD),
                         f"{self.TOLD} (tmux pr-watch-api-199-channel)")
        self.assertEqual(channeljoin.said("open session", "pr-watch-api-199-channel", None),
                         "the review joined its channel (open session, tmux pr-watch-api-199-channel)")
        self.assertEqual(channeljoin.said(None, None, "its review runs now"), "nobody joined its channel: its review runs now")

    def test_a_message_with_no_answer_says_the_join_waits_for_your_enter(self):
        why = channeltalk.no_answer_why
        self.assertEqual(why({"joined": channel.NOT_SENT, "joinWhy": self.TOLD}), self.TOLD)
        self.assertEqual(why({"joined": "fresh", "joinWhy": "Claude Code no longer has its session"}),
                         "its session runs but did not answer (busy, or its watch stopped): Open terminal shows it")
        self.assertEqual(why({"joinWhy": "tmux is not installed"}), "nobody joined: tmux is not installed")
        self.assertEqual(why({}), "it is still joining")
        self.assertEqual(why({"left": "2026-10-05T11:00:00Z", "joinWhy": "its session ended"}), "its session ended")


if __name__ == "__main__":
    unittest.main()
