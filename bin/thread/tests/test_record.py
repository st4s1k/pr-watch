"""The thread feature on the test kit (tests/kit.py): what is said about each finding, what waits for an answer, what
goes to each side, and the file written only when it changed. Seconds: no install, no dashboard, no session."""
import json
import os
import sys
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from thread import api as thread  # noqa: E402
from kit import Kit  # noqa: E402


class Record(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir
        self.now = self.kit.clock()

    def say(self, sender, ids, text, minutes=0, kind=thread.REPLY, who=None):
        to = thread.YOU if sender in (thread.REVIEW, thread.PR_WATCH) else thread.REVIEW
        return thread.say(self.state, "api", 199, sender, to, ids, text, self.now + timedelta(minutes=minutes), kind,
                          who)

    def entry(self):
        return thread.of(self.state, "api", 199)

    def test_each_finding_shows_the_replies_that_name_it_oldest_first(self):
        self.say(thread.YOU, ["f1", "f3"], "fixed locally", who="API-12")
        self.say(thread.REVIEW, ["f1"], "read it: fixed locally", 2)
        self.say(thread.PR_WATCH, ["f2"], "f2 marked done on the card", 3, kind="mark")
        threads = thread.threads(self.entry())
        self.assertEqual([(one["who"], one["text"]) for one in threads["f1"]],
                         [("API-12", "fixed locally"), ("review", "read it: fixed locally")])
        self.assertEqual([one["text"] for one in threads["f3"]], ["fixed locally"])
        self.assertNotIn("f2", threads, "a mark is no reply")
        self.assertEqual(self.kit.files(), ["talk.json", "talk.json.lock"])

    def test_a_reply_keeps_its_diff_beside_its_text_and_says_who_sent_it(self):
        thread.say(self.state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "fixed locally", self.now,
                   diff="\n+    return\n\n")
        thread.say(self.state, "api", 199, thread.REVIEW, thread.YOU, ["f1"], "read it", self.now, diff=" \n")
        log = self.entry()["log"]
        self.assertEqual((log[0]["text"], log[0]["diff"], "diff" in log[1]), ("fixed locally", "+    return", False),
                         "its blank lines around it go, and an empty one is not kept")
        self.assertEqual([(one["from"], one.get("diff")) for one in thread.threads(self.entry())["f1"]],
                         [(thread.YOU, "+    return"), (thread.REVIEW, None)])

    def test_a_question_waits_for_the_reviews_answer_and_a_note_does_not(self):
        self.say(thread.YOU, ["f1"], "why is this a problem?")
        self.say(thread.YOU, ["f2"], "noted, ready to push")
        self.say(thread.YOU, ["f3"], "fixed locally")
        self.assertEqual(sorted(thread.waiting(self.entry())), ["f1", "f3"], "a question and a fix to read wait")
        self.say(thread.REVIEW, ["f1", "f3"], "read it", 5)
        self.assertEqual(thread.waiting(self.entry()), {}, "answered")
        self.assertFalse(thread.asks("noted, ready to push"))
        self.assertTrue(thread.asks("Can you check the bound?"))

    def test_a_reply_waits_only_on_the_finding_it_was_about_never_on_a_new_one_given_its_id(self):
        """Bug (PR 90, 2026-10-08): once f1 to f3 were fixed, a new review numbered its findings from f1 again, and
        your session's replies on the earlier ones made the new ones wait for the review's answer."""
        self.say(thread.YOU, ["f1"], "Fixed: f1, please read it")
        self.say(thread.YOU, ["f2", "f3"], "why is this a problem?", 1)
        thread.told(self.state, "api", 199, ["f3", "f4"], self.now)
        thread.answer(self.state, "api", 199, ["f4"], thread.NOT_MINE, "API-12", "id-API-12", self.now, "not mine")
        later = (self.now + timedelta(hours=4)).strftime("%Y-%m-%dT%H:%M:%SZ")
        thread.reviewed(self.state, "api", 199, [{"id": "f1", "since": "new"}, {"id": "f2", "since": "new"},
                                                 {"id": "f3", "since": "earlier"}, {"id": "f4", "since": "new"}], later)
        self.assertEqual(self.entry()["raised"], {"f1": later, "f2": later},
                         "only a new finding whose id a reply named: f3 is the same finding, f4 had no reply")
        self.assertEqual((sorted(self.entry()["told"]), self.entry()["answers"]), (["f3"], {}),
                         "the earlier f4's telling and not-mine are not the new f4's")
        self.assertEqual(sorted(thread.waiting(self.entry())), ["f3"])
        self.assertEqual(thread.questions(self.entry(), ["f1", "f2"]), [], "nothing to ask the review again")
        self.assertEqual(sorted(thread.threads(self.entry())), ["f3"], "the new f1 and f2 show no earlier reply")
        self.say(thread.YOU, ["f1"], "does the new one loop too?", 4 * 60 + 1)
        self.assertEqual(sorted(thread.waiting(self.entry())), ["f1", "f3"], "a reply after it is about the new f1")
        self.assertEqual([one["text"] for one in thread.questions(self.entry(), ["f1", "f2"])],
                         ["does the new one loop too?"])
        self.assertEqual([one["text"] for one in thread.threads(self.entry())["f1"]], ["does the new one loop too?"])
        thread.reviewed(self.state, "api", 200, [{"id": "f1", "since": "new"}], later)
        thread.reviewed(self.state, "api", 199, [{"id": "f1", "since": "earlier"}], "2099-01-01T00:00:00Z")
        self.assertEqual((thread.of(self.state, "api", 200), self.entry()["raised"]["f1"]), ({}, later),
                         "no thread started for a PR with no reply, and a finding still there is no new one")

    def test_a_word_on_a_check_waits_for_nobody_and_a_new_failure_starts_its_thread_empty(self):
        """2026-10-12, trading #198: your session's word on a failing check goes to no review; a later failure of the
        check is a new one, as a finding raised again is."""
        thread.say(self.state, "api", 199, thread.YOU, thread.PR_WATCH, ["check:labeler"], "is it needed?", self.now)
        self.assertEqual(thread.waiting(self.entry()), {}, "no review answers a check")
        self.assertEqual(thread.due(self.entry(), thread.REVIEW)[0], [])
        self.assertEqual([one["text"] for one in thread.threads(self.entry())["check:labeler"]], ["is it needed?"])
        thread.anew(self.state, "api", 199, ["check:labeler", "check:test"], self.now + timedelta(minutes=5))
        self.assertNotIn("check:labeler", thread.threads(self.entry()), "the word was about the earlier failure")
        self.assertEqual(sorted(self.entry()["raised"]), ["check:labeler"], "check:test had no word")
        self.assertEqual([thread.is_check(one) for one in ("check:labeler", "f1", "c14701")], [True, False, False])

    def test_the_questions_behind_an_answer_owed_are_your_sessions_since_the_reviews_last_answer(self):
        self.say(thread.YOU, ["f1"], "why?")
        self.say(thread.REVIEW, ["f1"], "because", 1)
        self.say(thread.YOU, ["f1", "f2"], "and now, fixed?", 2)
        self.say(thread.YOU, ["f2"], "please read it", 3)
        self.say(thread.YOU, ["f3"], "f3?", 4)
        texts = lambda *args: [one["text"] for one in thread.questions(self.entry(), *args)]  # noqa: E731
        self.assertEqual(texts(["f1", "f2"]), ["and now, fixed?", "please read it"], "not what the review answered")
        self.assertEqual(texts(["f2"], 3), ["and now, fixed?"], "upto: only those given already")
        thread.asked_again(self.state, "api", 199, self.now)
        self.assertEqual(self.entry()["askedAgain"], self.now.strftime("%Y-%m-%dT%H:%M:%SZ"))

    def test_each_side_gets_its_messages_once(self):
        self.say(thread.YOU, ["f1"], "why?")
        self.say(thread.REVIEW, ["f1"], "it loops")
        to_review, end = thread.due(self.entry(), thread.REVIEW)
        self.assertEqual(([one["text"] for one in to_review], end), (["why?"], 2))
        thread.given(self.state, "api", 199, thread.REVIEW, end)
        self.assertEqual(thread.due(self.entry(), thread.REVIEW)[0], [])
        self.assertEqual([one["text"] for one in thread.due(self.entry(), thread.YOU)[0]], ["it loops"],
                         "the other side's")
        thread.given(self.state, "api", 199, thread.REVIEW, 1)
        self.assertEqual(self.entry()["given"]["review"], 2, "never back")

    def test_the_reviews_answer_keeps_the_session_of_the_reply_it_answers_and_goes_there_once(self):
        """2026-10-08: a reply from one session while another was told; the answer went to the one told."""
        thread.say(self.state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "why?", self.now, session="id-API-12")
        thread.say(self.state, "api", 199, thread.YOU, thread.REVIEW, ["f2", "f3"], "fixed locally", self.now,
                   session="id-API-7")
        self.say(thread.YOU, ["f4"], "noted")
        entry = self.entry()
        self.assertEqual((thread.asker(entry, ["f1"]), thread.asker(entry, ["f3"]), thread.asker(entry, ["f1", "f2"])),
                         ("id-API-12", "id-API-7", "id-API-7"), "the last reply that names one of them")
        self.assertEqual((thread.asker(entry, ["f4"]), thread.asker(entry, ["f9"])), (None, None),
                         "a reply from a session not known, and none")
        answer = thread.say(self.state, "api", 199, thread.REVIEW, thread.YOU, ["f1"], "it loops", self.now,
                            goes_to="id-API-12")
        self.assertEqual((answer["for"], "session" in answer, "for" in self.entry()["log"][3]),
                         ("id-API-12", False, True))
        later = self.say(thread.REVIEW, ["f2"], "read it", 1)
        thread.went(self.state, "api", 199, [answer])
        self.assertEqual(thread.due(self.entry(), thread.YOU), ([later], 5), "one that went is not given again")

    def test_one_run_takes_the_threads_and_a_dead_one_is_taken_again(self):
        self.assertTrue(thread.claim(self.state, "api", 199, self.now))
        self.assertFalse(thread.claim(self.state, "api", 199, self.now + timedelta(minutes=1)))
        self.assertTrue(thread.claim(self.state, "api", 199, self.now + thread.AGAIN), "its process died")
        thread.release(self.state, "api", 199)
        self.assertEqual(thread.read(self.state), {}, "an entry left empty goes")

    def test_findings_told_to_your_session_wait_for_its_answer(self):
        thread.told(self.state, "api", 199, ["f1", "f2"], self.now)
        self.assertEqual(sorted(thread.unanswered(self.entry())), ["f1", "f2"])
        self.say(thread.YOU, ["f2"], "not relevant: the caller retries", 1)
        self.say(thread.REVIEW, ["f1"], "f1 matters", 2)
        self.assertEqual(sorted(thread.unanswered(self.entry())), ["f1"], "only your session's answer counts")

    def test_a_reply_keeps_the_folder_of_its_fix_and_why_nobody_answers(self):
        thread.say(self.state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "fixed locally", self.now,
                   folder="/work/api-199")
        thread.say(self.state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "why?", self.now)
        self.assertEqual([message.get("folder") for message in self.entry()["log"]], ["/work/api-199", None])
        thread.nobody(self.state, "api", 199, "tmux is not installed")
        self.assertEqual(self.entry()["nobody"], "tmux is not installed")
        thread.nobody(self.state, "api", 199, "")
        self.assertNotIn("nobody", self.entry())

    def test_the_file_is_written_only_when_the_threads_changed_and_a_merged_prs_goes(self):
        self.say(thread.YOU, ["f1"], "why?")
        thread.given(self.state, "api", 199, thread.YOU, 0)
        path = thread.path(self.state)
        os.utime(path, (1, 1))
        thread.given(self.state, "api", 199, thread.YOU, 0)
        thread.release(self.state, "api", 199)
        self.assertEqual(os.path.getmtime(path), 1, "nothing changed: not written, the page is not told to read again")
        self.assertEqual(thread.drop(self.state, ["api#199", "web#5"]), ["api#199"])
        self.assertEqual(thread.read(self.state), {})
        self.assertEqual(thread.drop(self.state, ["api#199"]), [])

    def test_what_an_older_version_kept_reads_on_in_the_same_file(self):
        """The maintainer (2026-10-06): "ok" to "thread" for what was "talk"; what was kept keeps working. The file
        keeps its name: a pass running across an update on the version it started on writes it at its end."""
        reply = {"at": "2026-10-06T20:27:00Z", "from": "you", "to": "review", "ids": ["f1"], "text": "fixed locally",
                 "kind": "reply", "who": "API-12"}
        with open(os.path.join(self.state, "talk.json"), "w") as out:
            json.dump({"api#199": {"log": [reply]}}, out)
        self.say(thread.REVIEW, ["f1"], "read it: fixed locally", 2)
        self.assertEqual([one["who"] for one in thread.threads(self.entry())["f1"]], ["API-12", "review"])
        self.assertEqual(self.kit.files(), ["talk.json", "talk.json.lock"], "one file, as before")


if __name__ == "__main__":
    unittest.main()
