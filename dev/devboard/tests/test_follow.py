"""runner/follow.py: a runner session followed live in a window of its own (the dev board's Session, and a click on a
runner's name in Sessions): its transcript found from its pid, each step in plain lines (its words, its thinking when
the transcript keeps it, each command, read, edit with its change, each result cut short), and the end said once the
session's process is gone. Everything runs in temp folders: a made-up HOME and transcript.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_follow.py'
"""
import json
import os
import re
import shutil
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner"))
import follow as F  # noqa: E402

PLAIN = re.compile(r"\x1b\[[0-9;]*m")
os.environ["TZ"] = "UTC"                                  # each step's time as this Mac shows it: UTC here
time.tzset()


def plain(lines):
    return [PLAIN.sub("", line) for line in lines]


def said(content, role="assistant", at="2026-10-13T18:31:05.000Z"):
    return {"type": role, "timestamp": at, "message": {"role": role, "content": content}}


class Lines(unittest.TestCase):
    def test_its_words_and_its_thinking_when_kept_an_empty_thinking_says_nothing(self):
        self.assertEqual(plain(F.lines_of(said([{"type": "text", "text": "I will fix the read.\nThen test it."}]))),
                         ["18:31 claude  I will fix the read.", "              Then test it."])
        self.assertEqual(plain(F.lines_of(said([{"type": "thinking", "thinking": ""}]))), [])
        self.assertEqual(plain(F.lines_of(said([{"type": "thinking", "thinking": "Which file reads it?"}]))),
                         ["18:31 think   Which file reads it?"])

    def test_each_tool_in_one_line_an_edit_with_its_change(self):
        run = said([{"type": "tool_use", "name": "Bash", "input": {"command": "tests/run.sh test_x\necho done"}}])
        self.assertEqual(plain(F.lines_of(run)), ["18:31 run     tests/run.sh test_x", "              echo done"])
        edit = said([{"type": "tool_use", "name": "Edit", "input": {"file_path": "/w/a.py", "old_string": "a = 1",
                                                                     "new_string": "a = 2\nb = 3"}}])
        self.assertEqual(plain(F.lines_of(edit)), ["18:31 edit    /w/a.py", "              - a = 1", "              + a = 2",
                                                    "              + b = 3"])
        read = said([{"type": "tool_use", "name": "Read", "input": {"file_path": "/w/b.py", "offset": 10}}])
        self.assertEqual(plain(F.lines_of(read)), ["18:31 read    /w/b.py"])

    def test_a_result_cut_after_its_first_lines_an_error_said_so(self):
        out = "\n".join("line %d" % i for i in range(1, 21))
        lines = plain(F.lines_of(said([{"type": "tool_result", "content": out}], role="user")))
        self.assertEqual(lines[:2], ["              line 1", "              line 2"])
        self.assertEqual(lines[-1], "              … 14 more lines")
        self.assertEqual(len(lines), 7)
        bad = plain(F.lines_of(said([{"type": "tool_result", "is_error": True, "content": [{"type": "text", "text": "no such file"}]}],
                                    role="user")))
        self.assertEqual(bad, ["              ✕ no such file"])

    def test_the_prompt_in_one_line_with_its_length(self):
        lines = plain(F.lines_of(said("Build the item.\n" + "rule\n" * 40, role="user")))
        self.assertEqual(lines, ["18:31 prompt  Build the item. (41 lines)"])


class Follow(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.home, True)

    def test_the_transcript_found_from_the_pid_none_while_it_has_none(self):
        os.makedirs(os.path.join(self.home, ".claude", "sessions"))
        with open(os.path.join(self.home, ".claude", "sessions", "4242.json"), "w") as f:
            json.dump({"pid": 4242, "sessionId": "abc-1", "cwd": "/w/x"}, f)
        self.assertIsNone(F.transcript_of(self.home, "4242"))
        os.makedirs(os.path.join(self.home, ".claude", "projects", "-w-x"))
        path = os.path.join(self.home, ".claude", "projects", "-w-x", "abc-1.jsonl")
        open(path, "w").close()
        self.assertEqual(F.transcript_of(self.home, "4242"), path)
        self.assertIsNone(F.transcript_of(self.home, "1"))

    def test_it_shows_what_is_there_then_what_comes_and_the_end_once_the_session_is_gone(self):
        path = os.path.join(self.home, "t.jsonl")
        with open(path, "w") as f:
            f.write(json.dumps(said([{"type": "text", "text": "first"}])) + "\n")
        out, beats = [], []

        def sleep(_):
            beats.append(1)
            if len(beats) == 1:
                with open(path, "a") as f:
                    f.write(json.dumps(said([{"type": "text", "text": "second"}])) + "\n" + '{"type": "assist')
        F.follow(path, alive=lambda: len(beats) < 3, write=out.append, sleep=sleep)
        self.assertEqual(plain(out), ["18:31 claude  first", "18:31 claude  second", "", "— the session ended —"])


class Title(unittest.TestCase):
    def test_the_window_is_named_after_the_session(self):
        self.assertEqual(F.title("97811", "build"), "\x1b]0;Session · build · pid 97811\x07")
        self.assertEqual(F.title("97811", ""), "\x1b]0;Session · pid 97811\x07")

class Close(unittest.TestCase):
    def test_ctrl_c_closes_the_window_and_says_the_session_goes_on(self):
        out = []
        def stopped(*a, **k):
            raise KeyboardInterrupt
        saved = (F.transcript_of, F.follow, F.print_line, sys.argv)
        F.transcript_of, F.follow, F.print_line, sys.argv = (lambda h, p: "/t.jsonl"), stopped, out.append, ["follow.py", "1"]
        try:
            F.main()
        finally:
            F.transcript_of, F.follow, F.print_line, sys.argv = saved
        self.assertEqual(plain(out)[-1].strip(), "Closed. The session goes on: this window only showed it.")

if __name__ == "__main__":
    unittest.main()
