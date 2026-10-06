"""The talk feature on the test kit (tests/kit.py): what is said about each finding, what waits for an answer, what
goes to each side, and the file written only when it changed. Seconds: no install, no dashboard, no session."""
import os
import sys
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from talk import api as talk  # noqa: E402
from kit import Kit  # noqa: E402


class Record(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir
        self.now = self.kit.clock()

    def say(self, sender, ids, text, minutes=0, kind=talk.REPLY, who=None):
        to = talk.YOU if sender in (talk.REVIEW, talk.PR_WATCH) else talk.REVIEW
        return talk.say(self.state, "api", 199, sender, to, ids, text, self.now + timedelta(minutes=minutes), kind, who)

    def entry(self):
        return talk.of(self.state, "api", 199)

    def test_each_finding_shows_the_replies_that_name_it_oldest_first(self):
        self.say(talk.YOU, ["f1", "f3"], "fixed locally", who="API-12")
        self.say(talk.REVIEW, ["f1"], "read it: fixed locally", 2)
        self.say(talk.PR_WATCH, ["f2"], "f2 marked done on the card", 3, kind="mark")
        threads = talk.threads(self.entry())
        self.assertEqual([(one["who"], one["text"]) for one in threads["f1"]],
                         [("API-12", "fixed locally"), ("review", "read it: fixed locally")])
        self.assertEqual([one["text"] for one in threads["f3"]], ["fixed locally"])
        self.assertNotIn("f2", threads, "a mark is no talk")
        self.assertEqual(self.kit.files(), ["talk.json", "talk.json.lock"])

    def test_a_question_waits_for_the_reviews_answer_and_a_note_does_not(self):
        self.say(talk.YOU, ["f1"], "why is this a problem?")
        self.say(talk.YOU, ["f2"], "noted, ready to push")
        self.say(talk.YOU, ["f3"], "fixed locally")
        self.assertEqual(sorted(talk.waiting(self.entry())), ["f1", "f3"], "a question and a fix to read wait")
        self.say(talk.REVIEW, ["f1", "f3"], "read it", 5)
        self.assertEqual(talk.waiting(self.entry()), {}, "answered")
        self.assertFalse(talk.asks("noted, ready to push"))
        self.assertTrue(talk.asks("Can you check the bound?"))

    def test_each_side_gets_its_messages_once(self):
        self.say(talk.YOU, ["f1"], "why?")
        self.say(talk.REVIEW, ["f1"], "it loops")
        to_review, end = talk.due(self.entry(), talk.REVIEW)
        self.assertEqual(([one["text"] for one in to_review], end), (["why?"], 2))
        talk.given(self.state, "api", 199, talk.REVIEW, end)
        self.assertEqual(talk.due(self.entry(), talk.REVIEW)[0], [])
        self.assertEqual([one["text"] for one in talk.due(self.entry(), talk.YOU)[0]], ["it loops"], "the other side's")
        talk.given(self.state, "api", 199, talk.REVIEW, 1)
        self.assertEqual(self.entry()["given"]["review"], 2, "never back")

    def test_one_run_takes_the_talk_and_a_dead_one_is_taken_again(self):
        self.assertTrue(talk.claim(self.state, "api", 199, self.now))
        self.assertFalse(talk.claim(self.state, "api", 199, self.now + timedelta(minutes=1)))
        self.assertTrue(talk.claim(self.state, "api", 199, self.now + talk.AGAIN), "its process died")
        talk.release(self.state, "api", 199)
        self.assertEqual(talk.read(self.state), {}, "a talk left empty goes")

    def test_findings_told_to_your_session_wait_for_its_answer(self):
        talk.told(self.state, "api", 199, ["f1", "f2"], self.now)
        self.assertEqual(sorted(talk.unanswered(self.entry())), ["f1", "f2"])
        self.say(talk.YOU, ["f2"], "not relevant: the caller retries", 1)
        self.say(talk.REVIEW, ["f1"], "f1 matters", 2)
        self.assertEqual(sorted(talk.unanswered(self.entry())), ["f1"], "only your session's answer counts")

    def test_the_folders_your_session_sits_in_newest_first_and_why_nobody_answers(self):
        for folder in ("/a", "/b", "/a"):
            talk.seen_in(self.state, "api", 199, folder)
        self.assertEqual(self.entry()["folders"], ["/a", "/b"])
        talk.nobody(self.state, "api", 199, "tmux is not installed")
        self.assertEqual(self.entry()["nobody"], "tmux is not installed")
        talk.nobody(self.state, "api", 199, "")
        self.assertNotIn("nobody", self.entry())

    def test_the_file_is_written_only_when_the_talk_changed_and_a_merged_prs_goes(self):
        self.say(talk.YOU, ["f1"], "why?")
        talk.given(self.state, "api", 199, talk.YOU, 0)
        path = talk.path(self.state)
        os.utime(path, (1, 1))
        talk.given(self.state, "api", 199, talk.YOU, 0)
        talk.release(self.state, "api", 199)
        self.assertEqual(os.path.getmtime(path), 1, "nothing changed: not written, the page is not told to read again")
        self.assertEqual(talk.drop(self.state, ["api#199", "web#5"]), ["api#199"])
        self.assertEqual(talk.read(self.state), {})
        self.assertEqual(talk.drop(self.state, ["api#199"]), [])


if __name__ == "__main__":
    unittest.main()
