"""pr-watch-ctl.sh ticket-needed (bin/newticket/neededctl.py): a ticket's session says a ticket is needed with a what and a why,
kept for My tickets; it takes its story from the kept read, its notes from the ticket's folder without a pasted secret, and
says "asked again" the second time. Bad words are exit 2 with the usage. A temp state folder; nothing reaches Jira."""
import io
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from newticket import api as newticket  # noqa: E402
from tickets import api as tickets, read  # noqa: E402
from newticket import neededctl as ticketneededctl  # noqa: E402

AT = "2026-10-21T10:00:00Z"
WORDS = ["SHOP-4954", "--what", "Refund in the payments service", "--why", "Another repo, outside the criteria"]


class Command(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="needed-ctl-")
        self.addCleanup(shutil.rmtree, self.state, True)
        files.write_json(read.path(self.state), {"rows": [{"key": "SHOP-4954", "subtask": True, "parent": {"key": "SHOP-4953"}}]})
        self.shown = []

    def run_ctl(self, *words, environ=None, by="the story's session"):
        return ticketneededctl.run(self.state, list(words), environ or {}, AT, show=lambda *a, **k: self.shown.append((a, k)), by=by)

    def ask_id(self):
        self.run_ctl(*WORDS)
        return newticket.needed.listed(self.state)[0]["id"]

    def test_bad_words_are_exit_2_with_the_usage(self):
        for words in ((), ("SHOP-4954",), ("SHOP-4954", "--what", "a"), ("not-a-key", "--what", "a", "--why", "b"),
                      ("SHOP-4954", "--what", "a\nb", "--why", "b"), ("SHOP-4954", "--what", "x" * 301, "--why", "b")):
            code, said = self.run_ctl(*words)
            self.assertEqual(code, 2, words)
            self.assertIn("ticket-needed", said)
        self.assertEqual(newticket.needed.listed(self.state), [])

    def test_bad_words_of_done_are_exit_2_with_the_usage(self):
        for words in (("done",), ("done", "SHOP-4954", "x"), ("done", "not-a-key", "x", "--why", "y")):
            code, said = self.run_ctl(*words)
            self.assertEqual(code, 2, words)
            self.assertIn("ticket-needed-done", said)

    def test_a_good_call_keeps_the_ask_with_its_story_and_notes(self):
        os.makedirs(tickets.folder(self.state, "SHOP-4954"))
        with open(os.path.join(tickets.folder(self.state, "SHOP-4954"), "notes.md"), "w") as out:
            out.write("Plan: refund\npassword: hunter two\nthe other repo owns payments\n")
        code, said = self.run_ctl(*WORDS, environ={"CLAUDE_CODE_SESSION_ID": "s-ask"})
        self.assertEqual(code, 0, said)
        self.assertIn("SHOP-4954: a ticket is needed; it shows on My tickets.", said)
        self.assertNotIn("asked again", said)
        [found] = newticket.needed.listed(self.state)
        self.assertEqual((found["story"], found["session"], found["at"]), ("SHOP-4953", "s-ask", AT))
        self.assertTrue("the other repo owns payments" in found["notes"] and "hunter" not in found["notes"], found["notes"])
        self.assertIn("asked again", self.run_ctl(*WORDS)[1])

    def test_a_ticket_with_no_story_is_its_own(self):
        self.run_ctl("SHOP-9", "--what", "A change", "--why", "A reason")
        self.assertEqual(newticket.needed.listed(self.state)[0]["story"], "SHOP-9")

    def test_the_storys_session_takes_its_ask_back(self):
        ask_id = self.ask_id()
        why = "It went into PR 172 of the same ticket"
        code, said = self.run_ctl("done", "SHOP-4953", ask_id, "--why", why)
        self.assertEqual(code, 0, said)
        self.assertEqual(newticket.needed.listed(self.state), [])
        found = newticket.needed.get(self.state, ask_id)
        self.assertEqual(found["state"], "withdrawn")
        self.assertEqual((found["withdrawn"]["why"], found["withdrawn"]["by"], found["withdrawn"]["at"]), (why, "the story's session", AT))
        with open(os.path.join(self.state, "actions.log"), encoding="utf-8") as log:
            line = [one for one in log if ask_id in one and "took back" in one][0]
        self.assertTrue(why in line and "the story's session" in line, line)
        args, _ = self.shown[-1]
        self.assertEqual(args[2], "status")

    def test_an_ask_of_another_story_is_refused_and_stays(self):
        ask_id = self.ask_id()
        code, said = self.run_ctl("done", "SHOP-9", ask_id, "--why", "mine")
        self.assertEqual(code, 2, said)
        self.assertIn("stays", said)
        [still] = newticket.needed.listed(self.state)
        self.assertEqual((still["id"], still["state"]), (ask_id, "open"))
        code, said = self.run_ctl("done", "SHOP-4953", "nope", "--why", "mine")
        self.assertEqual(code, 2, said)
        self.assertIn(ask_id, said)
        self.assertEqual(len(newticket.needed.listed(self.state)), 1)

    def test_main_prints_what_run_says_and_gives_back_the_exit_code(self):
        """The command line (bin/ticketdraftctl.py needed): a good call prints on stdout, a bad one on stderr."""
        for words, code in ((WORDS, 0), (["SHOP-4954"], 2)):
            out, err = io.StringIO(), io.StringIO()
            with redirect_stdout(out), redirect_stderr(err):
                self.assertEqual(ticketneededctl.main(self.state, words, lambda *a, **k: None), code)
            self.assertEqual((bool(out.getvalue()), bool(err.getvalue())), (code == 0, code != 0), words)
        self.assertEqual(len(newticket.needed.listed(self.state)), 1, "the good call kept its ask")


if __name__ == "__main__":
    unittest.main()
