"""PR Watch's prompt hook never holds a prompt (bin/threadhint.py): it answers within its LIMIT, a read that stalls is
left for that prompt, and Errors records the hook that ran out of time. Seen 2026-10-16: a ticket's session sat in
"running UserPromptSubmit hook · 2m 19s", and PR Watch's send of your answer to it timed out. A temporary state
folder; the stall is an event never set, the limit cut to a fraction of a second. Seconds."""
import io
import os
import sys
import tempfile
import threading
import time
import unittest
from contextlib import redirect_stdout
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
import threadhint  # noqa: E402


class PromptHook(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.stall = threading.Event()
        self.addCleanup(self.stall.set)                # the stalled read ends with the test

    def hook(self, line):
        out = io.StringIO()
        with mock.patch.object(threadhint, "LIMIT", 0.2), \
                mock.patch.object(threadhint.prwatch, "load", lambda: {"state_dir": self.folder.name}), \
                mock.patch.object(threadhint, "line", line), \
                mock.patch.object(sys, "argv", ["threadhint.py", "s1", "/repos/api"]), redirect_stdout(out):
            began = time.monotonic()
            threadhint.main()
            return out.getvalue(), time.monotonic() - began

    def errors(self):
        try:
            with open(os.path.join(self.folder.name, "errors.log")) as source:
                return source.read()
        except OSError:
            return ""

    def test_a_hook_whose_github_read_stalls_answers_within_its_limit_and_errors_say_so(self):
        said, took = self.hook(lambda config, session, folder: self.stall.wait(60) and "late")
        self.assertEqual(said, "", "nothing for that prompt")
        self.assertLess(took, 2, "the prompt goes on")
        self.assertIn("prompt hook took over", self.errors())
        self.assertIn("/repos/api", self.errors())

    def test_a_quick_hook_prints_its_findings_and_records_nothing(self):
        said, _ = self.hook(lambda config, session, folder: "2 findings")
        self.assertEqual(said, "2 findings\n")
        self.assertEqual(self.errors(), "")

    def test_one_that_fails_says_nothing(self):
        said, _ = self.hook(lambda config, session, folder: 1 / 0)
        self.assertEqual((said, self.errors()), ("", ""))

    def test_its_limit_holds_a_prompt_under_5_seconds(self):
        self.assertLessEqual(threadhint.LIMIT, 4, "Python's start and the shell around it fit in the rest")


if __name__ == "__main__":
    unittest.main()
