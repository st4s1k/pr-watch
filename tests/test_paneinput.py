"""What a Claude Code window's input line holds (core/paneinput.py), read from its screen as tmux captures it: what
pr-watch pastes (your session's message to the review) is sent only once that line no longer holds it. Seen
2026-10-05: `❯ [Pasted text #1][Pasted text #2 +1 lines]` half an hour after the card said the review joined. Plain
functions: no sandbox, no tmux."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import paneinput  # noqa: E402

MESSAGE = "pr-watch brings 1 message from API-12, the Claude session on the branch of api #199: f1 fixed locally"
RULE = "─" * 40


class InputLine(unittest.TestCase):

    def test_the_last_prompt_line_is_the_input_and_a_paste_mark_or_the_first_words_hold_the_text(self):
        stuck = f"● Done.\n\n{RULE}\n❯ [Pasted text #1][Pasted text #2 +1 lines]\n{RULE}\n  ? for shortcuts\n"
        self.assertEqual(paneinput.input_line(stuck), "[Pasted text #1][Pasted text #2 +1 lines]")
        self.assertTrue(paneinput.holds(paneinput.input_line(stuck), MESSAGE))
        typed = f"{RULE}\n❯ {MESSAGE[:60]}\n{RULE}\n"
        self.assertTrue(paneinput.holds(paneinput.input_line(typed), MESSAGE), "a short paste shows as its own words")
        boxed = "╭──────╮\n│ > [Pasted text #1]   │\n╰──────╯\n"
        self.assertEqual(paneinput.input_line(boxed), "[Pasted text #1]", "an older Claude Code draws a box")

    def test_an_empty_input_or_another_text_is_sent_and_no_prompt_tells_nothing(self):
        empty = f"> a quote in the answer\n{RULE}\n❯ \n{RULE}\n"
        self.assertEqual(paneinput.input_line(empty), "", "the input box is the lowest prompt on the screen")
        self.assertFalse(paneinput.holds("", MESSAGE))
        self.assertFalse(paneinput.holds('Try "how does the retry work"', MESSAGE), "a hint in an empty input")
        self.assertIsNone(paneinput.input_line("Pane is dead (status 0)\n"))

    def test_sent_also_when_the_sessions_log_got_it_with_no_prompt_on_the_screen(self):
        log = os.path.join(TESTS, "test_paneinput.py")                 # this file holds the message's words
        with mock.patch.object(paneinput, "screen", return_value="Claude Code is starting…\n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", MESSAGE, log, os.path.getsize(log)))
            self.assertTrue(paneinput.sent("pr-watch-api-199", MESSAGE, log, 0))
            self.assertFalse(paneinput.sent("pr-watch-api-199", MESSAGE))
        with mock.patch.object(paneinput, "screen", return_value="❯ [Pasted text #1]\n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", MESSAGE))

    def test_a_log_kept_before_the_paste_decides_and_the_screen_then_does_not(self):
        """An input emptied by Ctrl-C or Esc sent nothing; the end of a pass still written to the log is not the
        message: with the session's log known, only the message in it after the paste says sent."""
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        log = os.path.join(folder, "5e55.jsonl")
        with open(log, "w") as out:
            out.write('{"type": "user", "message": "an earlier request"}\n')
        before = os.path.getsize(log)
        with mock.patch.object(paneinput, "screen", return_value="❯ \n"):
            self.assertFalse(paneinput.sent("pr-watch-api-199", MESSAGE, log, before, look=False))
            with open(log, "a") as out:
                out.write('{"type": "assistant", "message": "The pass is done."}\n')
            self.assertFalse(paneinput.sent("pr-watch-api-199", MESSAGE, log, before, look=False), "not the message")
            self.assertTrue(paneinput.sent("pr-watch-api-199", MESSAGE, log, before), "the screen, when it counts")
            with open(log, "a") as out:
                out.write('{"type": "user", "message": "pr-watch brings 1 message from API-12, the Claude session"}\n')
            self.assertTrue(paneinput.sent("pr-watch-api-199", MESSAGE, log, before, look=False))


if __name__ == "__main__":
    unittest.main()
