"""The question a session's last words ask, read from its Claude Code log (bin/core/sessionfile.py question()): a review
answering your session that ends its turn with a question in its own window, which nobody reads. 2026-10-07, a private
review agreed with your session's fix, then asked "Send it to API-12 and mark f1?" there; the card said "did not
answer (idle)" for good. No sandbox: a temporary log."""
import json
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from devsession import devsession  # noqa: E402
from core import sessionfile  # noqa: E402

REPLY = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/threadreply.py api 199 f1 \"read it\""


def given(text):
    return {"type": "user", "message": {"role": "user", "content": text}}


def queued(text):                                      # a message typed while the session was busy
    return {"type": "attachment", "attachment": {"type": "queued_command", "prompt": text}}


def says(*blocks):
    return {"type": "assistant", "message": {"role": "assistant", "content": list(blocks)}}


def text(words):
    return {"type": "text", "text": words}


def bash(command):
    return {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": command, "description": "x"}}


def result():
    return {"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1",
                                                                      "content": "ok"}]}}


class Asks(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.count = 0

    def log(self, *entries, before=b""):
        self.count += 1                                   # a new file each time: the read is kept per file
        path = os.path.join(self.tmp, f"s-review-{self.count}.jsonl")
        with open(path, "wb") as out:
            out.write(before + b"".join(json.dumps(entry).encode() + b"\n" for entry in entries))
        return path

    def test_a_turn_that_ends_with_a_question_is_that_question(self):
        path = self.log(given("<pasted_content>pr-watch brings 1 message from API-12: f1 fixed locally"),
                        says(bash("localreview.py read api 199")), result(),
                        says(text("The local fix closes f1: the loop stops after three tries. Ready to push.\n\n"
                                  "**Send it to API-12 and mark f1?**")))
        self.assertEqual(sessionfile.question(path), "Send it to API-12 and mark f1?", "its last sentence, bare")

    def test_a_reply_on_one_finding_does_not_hide_a_question_about_another(self):
        """The card asks only while a finding still waits: a reply on f1 answers f1, not the question about f2."""
        path = self.log(given("f1 and f2 fixed locally"), says(bash(REPLY)), result(),
                        says(text("Replied on f1. Mark f2 fixed locally and send it? (yes/no)")))
        self.assertEqual(sessionfile.question(path), "Mark f2 fixed locally and send it?", "its \"(yes/no)\" left out")
        path = self.log(given("f2 fixed locally"), says(text("Mark f2 and send it?\n\n(yes/no)")))
        self.assertEqual(sessionfile.question(path), "Mark f2 and send it?", "also on a line of its own")

    def test_a_question_before_the_last_message_given_is_not_its_last_words(self):
        self.assertEqual(sessionfile.question(self.log(says(text("Shall I?")), given("go on"))), "")
        self.assertEqual(sessionfile.question(self.log(says(text("Shall I?")), queued("go on"))), "",
                         "also a message typed while it was busy")
        self.assertEqual(sessionfile.question(self.log(given("m"), says(text("Shall I?")),
                                                       {"type": "user", "isMeta": True, "message": {"content": "x"}})),
                         "Shall I?", "Claude Code's own lines are no message")

    def test_words_that_ask_nothing_or_come_before_a_call_are_no_question(self):
        self.assertEqual(sessionfile.question(self.log(given("m"), says(text("Read it: f1 fixed locally.")))), "")
        self.assertEqual(sessionfile.question(self.log(given("m"), says(text("Shall I read it?"), bash("git status")),
                                                       result())), "", "its last words are a call's, not the question")

    def test_no_log_or_an_unreadable_one_is_no_question(self):
        self.assertEqual(sessionfile.question(None), "")
        self.assertEqual(sessionfile.question(os.path.join(self.tmp, "gone.jsonl")), "")
        self.assertEqual(sessionfile.question(self.log(before=b"not json\n")), "")

    def test_only_the_logs_end_is_read(self):
        filler = b"#" * 1023 + b"\n"                       # lines that are no entry
        path = self.log(says(text("Mark it?")))
        with open(path, "ab") as out:
            out.write(filler * (sessionfile.LAST_TURN // len(filler) + 1))
        self.assertEqual(sessionfile.question(path), "", "a question further back than the end read is not seen")
        self.assertEqual(sessionfile.question(self.log(says(text("Mark it?")), before=filler * 600)), "Mark it?")

    def test_a_long_question_is_one_line_at_most_shown(self):
        path = self.log(given("m"), says(text("Ready. Should I " + "really " * 60 + "mark f1?")))
        found = sessionfile.question(path)
        self.assertEqual(len(found), sessionfile.QUESTION)
        self.assertTrue(found.startswith("Should I really"))

    def test_a_changed_log_is_read_again(self):
        path = self.log(given("m"), says(text("Mark it?")))
        self.assertEqual(sessionfile.question(path), "Mark it?")
        with open(path, "a") as out:
            out.write(json.dumps(says(bash(REPLY))) + "\n")
        self.assertEqual(sessionfile.question(path), "")

    def test_the_latest_request_typed_reads_the_same_log_end_and_skips_the_harnesss_lines(self):
        """devsession.asked() reads the same log end (sessionfile.tail()) and the same messages (typed())."""
        path = self.log(given("fix the retry loop"), given("<command-name>/clear</command-name>"), says(text("ok")))
        self.assertEqual([devsession.prompt_text(entry) for entry in sessionfile.tail(path, 4096, (b'"user"',))],
                         ["fix the retry loop", ""])


if __name__ == "__main__":
    unittest.main()
