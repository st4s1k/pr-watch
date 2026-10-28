"""A PR Watch session says what it does and what it waits for (bin/devsession/sessionnow.py, `pr-watch-ctl.sh now`): the command
keeps and clears its one line, and the Stop hook of its launch settings (bin/devsession/nowhook.py) sends a turn that ends with
background runs going and no line set this turn back once. Temporary folders; milliseconds."""
import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import clock  # noqa: E402
from devsession import nowhook  # noqa: E402
from devsession import nowlines  # noqa: E402
from devsession import sessionnow  # noqa: E402

T0, T1, T2 = "2026-10-19T13:00:00Z", "2026-10-19T13:05:00Z", "2026-10-19T13:10:00Z"
RUN = {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash",
                                                       "input": {"command": "mvn test", "run_in_background": True}}]}}
RESULT = {"type": "user", "message": {"content": [{"type": "tool_result", "content": "started"}]}}


def said(stamp, text="go on"):
    return {"type": "user", "timestamp": stamp.replace("Z", ".250Z"), "message": {"content": text}}


class Line(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def run_now(self, *args, at=T0, session="s1"):
        return sessionnow.run(self.tmp, list(args), session, at)

    def test_it_keeps_the_line_of_a_ticket_with_its_time(self):
        code, text = self.run_now("API-12", "test run waits", "--waits", "Fixing #108's Maven", "--on", "Fixing #108")
        self.assertEqual(code, 0, text)
        self.assertEqual(nowlines.read(self.tmp)["API-12"], {
            "doing": "test run waits", "waits": "Fixing #108's Maven", "on": "Fixing #108", "at": T0, "session": "s1"})

    def test_the_time_it_keeps_is_the_clock_s_stamp(self):
        self.assertEqual(sessionnow.run(self.tmp, ["API-12", "working"], "s1", clock.now())[0], 0)
        self.assertIsInstance(nowlines.read(self.tmp)["API-12"]["at"], str)

    def test_a_pr_is_named_by_its_repo_and_number(self):
        self.assertEqual(self.run_now("api", "199", "fixing the retry")[0], 0)
        self.assertEqual(nowlines.read(self.tmp)["api#199"]["doing"], "fixing the retry")

    def test_one_line_per_session_a_new_one_replaces_it(self):
        self.run_now("API-12", "first", "--waits", "a push", "--on", "GitHub")
        self.run_now("API-12", "second", at=T1)
        self.assertEqual(nowlines.read(self.tmp)["API-12"], {"doing": "second", "waits": "", "on": "", "at": T1,
                                                              "session": "s1"})

    def test_clear_does_not_look_up_the_session(self):
        self.run_now("API-12", "working")
        looked = []
        with mock.patch.object(sessionnow.home, "state_dir", return_value=self.tmp), \
                mock.patch.object(sessionnow.caller, "session_id", side_effect=lambda *_: looked.append(1)), \
                mock.patch.object(sys, "argv", ["now", "API-12", "--clear"]), \
                self.assertRaises(SystemExit) as out, contextlib.redirect_stdout(io.StringIO()):
            sessionnow.main()
        self.assertEqual((out.exception.code, looked, nowlines.read(self.tmp)), (0, [], {}))

    def test_clear_drops_the_line_and_a_missing_one_is_no_fault(self):
        self.run_now("API-12", "working")
        self.assertEqual(self.run_now("API-12", "--clear")[0], 0)
        self.assertEqual(nowlines.read(self.tmp), {})
        self.assertEqual(self.run_now("API-12", "--clear")[0], 0)

    def test_a_wait_names_who_and_what_or_is_refused(self):
        for args in (("API-12", "x", "--waits", "a push"), ("API-12", "x", "--on", "Lena"), ("API-12",), ("API-12", " ")):
            with self.subTest(args=args):
                code, text = self.run_now(*args)
                self.assertEqual(code, 2, text)
        self.assertEqual(nowlines.read(self.tmp), {})


class Hook(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.log = os.path.join(self.tmp, "s1.jsonl")

    def transcript(self, *entries):
        with open(self.log, "w") as out:
            out.writelines(json.dumps(entry) + "\n" for entry in entries)

    def stop(self, again=False, session="s1"):
        return nowhook.owed(self.tmp, {"session_id": session, "transcript_path": self.log, "stop_hook_active": again})

    def test_runs_going_and_no_line_sends_the_turn_back_once(self):
        self.transcript(said(T0), RUN, RESULT)
        self.assertIn("pr-watch-ctl.sh now", self.stop())
        self.assertEqual(self.stop(again=True), "", "once: the turn it was sent back for ends")

    def test_a_line_set_this_turn_lets_it_end(self):
        self.transcript(said(T0), RUN, RESULT)
        nowlines.keep(self.tmp, "API-12", {"doing": "x", "at": T1, "session": "s1"})
        self.assertEqual(self.stop(), "")

    def test_a_line_from_an_earlier_turn_or_another_session_does_not_count(self):
        self.transcript(said(T2), RUN, RESULT)
        nowlines.keep(self.tmp, "API-12", {"doing": "x", "at": T1, "session": "s1"})
        nowlines.keep(self.tmp, "API-13", {"doing": "y", "at": T2, "session": "s2"})
        self.assertIn("pr-watch-ctl.sh now", self.stop())

    def test_nothing_running_lets_it_end(self):
        self.transcript(said(T0), {"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}})
        self.assertEqual(self.stop(), "")

    def test_a_transcript_it_cannot_read_lets_it_end(self):
        self.assertEqual(self.stop(), "")
        self.assertEqual(nowhook.owed(self.tmp, {"session_id": "s1"}), "")


if __name__ == "__main__":
    unittest.main()
