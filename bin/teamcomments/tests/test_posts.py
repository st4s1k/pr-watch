"""The teammates' comments feature alone, on the test kit: Post, the reply your session drafted for a comment, posted
on GitHub in your name. Exactly the draft, once: never twice, never on a thread resolved, gone or answered since the
last read, and pr-watch never resolves one. Seconds: no install, no dashboard, no Chrome."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from teamcomments import api, read  # noqa: E402
from teamcomments.tests.fixtures import FRESH, NOW, READ, WRITE, Fixture, on_github, pr, said, thread  # noqa: E402


class Posts(Fixture, unittest.TestCase):

    def test_post_sends_exactly_the_draft_once_and_nothing_without_it(self):
        """Each reply the session drafted shows under its comment with Post: one click posts it on GitHub in your
        name; nothing is posted without it, and a second click posts nothing."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        draft = "Moved the save inside the transaction:\n\n```\nwith tx(): save()\n```"
        self.said_by_session(kit, "T1", "fixed", reply=draft)
        self.said_by_session(kit, "T2", "not changed")
        self.assertEqual(self.writes(kit), [], "nothing posted by the word alone")
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        self.assertEqual(self.writes(kit), [WRITE + ("-f", "thread=T1", "-f", "body=" + draft)],
                         "exactly the draft, in its thread")
        self.assertEqual([words[:6] for _, words, _ in kit.github.calls if words[:4] in (FRESH, WRITE)],
                         [FRESH + ("-f", "thread=T1"), WRITE + ("-f", "thread=T1")], "read again, then posted")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409, "once")
        self.assertEqual(len(self.writes(kit)), 1)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir)[0], 409, "no draft: nothing")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T9"}, kit.state_dir)[0], 404)
        self.assertEqual(handler({"repo": "api", "pr": 12}, kit.state_dir)[0], 400)
        [posted, _] = self.card(kit)["threads"]
        self.assertTrue(posted["answered"], "posted: answered at once, not counted, before the next read")
        self.assertEqual(posted["said"]["posted"], NOW)
        lena = dict(said(5, "lena", "No, the retry is still outside."), createdAt="2026-10-07T16:10:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), lena), thread("T2", said(2, "sam", "y")))
        self.cards(kit, updated="2026-10-07T16:15:00Z")
        self.check(kit)
        self.assertFalse(self.card(kit)["threads"][0]["answered"], "lena answered your post: open again")

    def test_a_post_that_may_have_landed_is_never_posted_twice_and_the_next_read_settles_it(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        self.said_by_session(kit, "T1", "not changed", reply="It stays: the retry wraps it.")
        kit.github.answers[WRITE] = RuntimeError("gh api: timed out after 30 s")
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"].split(".")[0]), (504, "Maybe posted: gh api: timed out after 30 s"))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409, "not posted again")
        del kit.github.answers[WRITE]
        kit.clock.move(minutes=5)
        self.cards(kit, updated="2026-10-07T16:04:00Z")
        self.check(kit)                                   # the next read: no reply of yours there, it did not land
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], "posted" in shown["said"]), (False, False), "open, and Post is back")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 200)
        mine = dict(said(6, "me", "It stays: the retry wraps it."), createdAt="2026-10-07T16:06:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), mine))
        self.cards(kit, updated="2026-10-07T16:07:00Z")
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertTrue(self.card(kit)["threads"][0]["answered"], "there: answered, as GitHub says")

    def test_comments_told_in_the_older_words_are_told_once_more(self):
        """Before this item your session never heard the command that says what it did with a comment, and Auto-push
        waits for that word: an open comment told in the older words is told again, once."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        os.makedirs(os.path.join(kit.state_dir, api.FOLDER), exist_ok=True)
        with open(os.path.join(kit.state_dir, api.FOLDER, "told.json"), "w") as out:
            json.dump({"api#12": {"ids": [1]}}, out)        # as an older version wrote it
        [again] = api.take(kit.state_dir, "api", 12)
        self.assertEqual((again["id"], again["label"]), (1, "c1"))
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "once")

    def test_a_reply_of_yours_on_github_takes_the_draft_and_post_away(self):
        """Item: "a reply of yours in the thread marks the comment answered (its draft and Post go)": your session
        replied on GitHub its own way; the draft it gave pr-watch is not posted on top of it."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.assertFalse(self.card(kit)["threads"][0]["replied"], "no reply of yours yet: the draft keeps Post")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it, see 4a1b2c3.")))
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["replied"], shown["answered"]), (True, True))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [])
        self.assertEqual([words for _, words, _ in kit.github.calls if words[:4] == FRESH], [], "the read says it")

    def test_a_resolved_thread_gets_no_post_and_pr_watch_never_resolves_one(self):
        """Item: "PR Watch itself still never resolves a thread": no resolve call anywhere in the feature, and
        nothing is posted to a thread resolved on GitHub."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"), resolved=True), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T2", said(2, "sam", "y")))
        self.said_by_session(kit, "T1", "not changed", reply="It stays.")
        self.said_by_session(kit, "T2", "not changed", reply="It stays too.")
        handler = kit.routes()[("POST", api.POST)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c1: it is resolved on GitHub"}))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir)[0], 200)
        resolves = [words for _, words, _ in kit.github.calls if any("resolveReviewThread" in one for one in words)]
        self.assertEqual(resolves, [], "pr-watch sends no resolve call")
        folder = os.path.join(REPO, "bin", "teamcomments")
        for name in sorted(os.listdir(folder)):
            if name.endswith(".py"):
                with open(os.path.join(folder, name)) as source:
                    self.assertNotIn("resolveReviewThread", source.read(), name)

    def test_a_post_github_refuses_can_be_posted_again(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        self.said_by_session(kit, "T1", "your call", reply="Needs a decision from the team.")
        kit.github.answers[WRITE] = RuntimeError("HTTP 403: no right")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (502, "Not posted: HTTP 403: no right"))
        self.assertNotIn("posted", self.card(kit)["threads"][0]["said"], "the draft is there to post again")

    def test_a_reply_of_yours_since_the_last_read_is_not_posted_twice(self):
        """Item: post-replies trusted the last read, not GitHub: your session replied on GitHub after the check's
        read. Post reads the thread again first: nothing is posted, it says so, and the card shows it answered."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.assertFalse(self.card(kit)["threads"][0]["answered"], "the last read has no reply of yours")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it, see 4a1b2c3.")))
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [], "not posted twice")
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["replied"], shown["answered"]), (True, True), "answered at once, as GitHub has it")
        self.assertNotIn("posted", shown["said"], "pr-watch did not post it")
        self.assertIn("api#12: your reply to lena's comment at src/db.py:42 not posted (your Post): a reply of yours "
                      "is there already", kit.lines)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409)
        self.assertEqual(len([words for _, words, _ in kit.github.calls if words[:4] == FRESH]), 1,
                         "a second click: refused from the read kept, no new read")

    def test_a_thread_resolved_or_gone_since_the_last_read_gets_no_post(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.said_by_session(kit, "T2", "fixed", reply="Renamed it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), resolved=True))
        kit.github.answers[FRESH + ("-f", "thread=T2")] = RuntimeError(   # deleted on GitHub: gh fails with its words
            "GraphQL: Could not resolve to a node with the global id of 'T2'")
        handler = kit.routes()[("POST", api.POST)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c1: it is resolved on GitHub"}))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c2: it is no longer on GitHub"}))
        self.assertEqual(self.writes(kit), [])
        [resolved, gone] = self.card(kit)["threads"]
        self.assertEqual((resolved["resolved"], resolved["answered"]), (True, True), "resolved at once")
        self.assertEqual((gone["resolved"], gone["answered"]), (False, False), "the next check drops it")

    def test_your_reply_with_a_teammates_comment_after_it_is_not_posted_again(self):
        """Your session replied on GitHub, then lena answered it: your reply is not the last, but it is newer than the
        comments your session's word saw, so the draft is not posted on top of it."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it."), said(3, "lena", "Thanks, and?")))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [])
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["said"], len(shown["comments"])), (False, None, 3),
                         "lena's new comment shows, open, and waits for a new word")

    def test_a_teammates_comment_after_your_sessions_word_holds_the_draft(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(3, "lena", "Also the retry, please.")))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: lena commented after your "
                                                             "session's word, so it waits for a new one"))
        self.assertEqual(self.writes(kit), [])
        self.assertIsNone(self.card(kit)["threads"][0]["said"], "the word no longer holds")

    def test_a_thread_kept_during_a_check_is_not_written_over_by_it(self):
        """A Post keeps the thread it read (read.keep()) while a check runs: the check's write takes the file's copy
        of each PR it did not read now, so the card does not go back to the older read."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        before = api.found(kit.state_dir)                 # what the check read at its start
        answered = read.thread(thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it.")), "me")
        read.keep(kit.state_dir, "api#12", answered)      # a Post, meanwhile
        read.write(kit.state_dir, dict(before, **{"api#13": {"threads": []}}), {"api#13"})
        self.assertEqual(api.found(kit.state_dir)["api#12"]["threads"], [answered], "kept")
        self.assertEqual(api.found(kit.state_dir)["api#13"], {"threads": []}, "read now: as read")
        read.write(kit.state_dir, before, {"api#12"})
        self.assertEqual(api.found(kit.state_dir), before, "read now: the check's read wins, and #13 is gone")

    def test_a_thread_that_does_not_read_again_posts_nothing_and_keeps_the_draft(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        kit.github.answers[FRESH] = RuntimeError("gh api: timed out after 30 s")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (502, "Not posted: the thread was not read again on GitHub "
                                                             "first: gh api: timed out after 30 s"))
        self.assertEqual(self.writes(kit), [])
        self.assertNotIn("posted", self.card(kit)["threads"][0]["said"], "Post is there to try again")


if __name__ == "__main__":
    unittest.main()
