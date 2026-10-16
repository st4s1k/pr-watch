"""The teammates' comments feature alone, on the test kit: Post every reply (readback.py). A "not changed" reply posted
with the switch on holds Merge until the comment's author reads it: they reply, resolve the thread, or approve the PR
after your reply; an approving review's note holds nothing; off, a posted reply answers the comment as before. Item:
"A reply that changes nothing posts itself after the push, and Merge waits for that teammate" (the maintainer,
2026-10-13: "consistency and congruency is key, take from ticket workflow the inspiration and make it automated").
Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
import mergefacts  # noqa: E402
from automerge import rules  # noqa: E402
from teamcomments import api, read, said as words  # noqa: E402
from teamcomments.tests.fixtures import (READ, TALK, Fixture, no_line_on_github, on_github, pr, review,  # noqa: E402
                                         said, talk, thread)

LENA = thread("T1", said(1, "lena", "Wrap the save in a transaction."))
NO = "The retry wraps this call already, so it stays."
NOTE = "Small comment, it was this way before, just without the wait for the event."   # an approval's note


class ReadBack(Fixture, unittest.TestCase):

    def posted(self, *reviews, switch=True, first=LENA, conversation=()):
        """lena's comment on src/db.py:42 (or the thread `first`), said not changed by your session, its reply posted
        from the card at 16:00 with Post every reply `switch`; reviews and conversation: the PR's reviews and comments
        in its conversation GitHub has at the read after it."""
        kit = self.kit(pr(first))
        kit.settings_now["post_every_reply"] = {"on": switch}
        self.cards(kit)
        self.check(kit)
        on_github(kit, first)
        self.said_by_session(kit, "T1", "not changed", reply=NO)
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        mine = dict(said(2, "me", NO), createdAt="2026-10-07T16:00:00Z")
        kit.github.answers[READ] = pr(dict(first, comments={"nodes": first["comments"]["nodes"] + [mine]}),
                                      reviews=reviews, comments=conversation)
        self.cards(kit, updated="2026-10-07T16:05:00Z")
        self.check(kit)
        return kit

    def merge(self, kit):
        """What Merge says of the PR, approved and green, as the card counts what is open on it."""
        facts = mergefacts.of({"head": "h1", "base": "main", "reviewDecision": "APPROVED", "approvedAt": {"h1": "x"},
                               "ci": {"state": "green"}, "staleMain": None, "mergeable": "MERGEABLE",
                               "compared": {"behind": 0}},
                              None, [], self.card(kit), False, False)
        return rules.waits(facts, "main")[1]

    def test_a_posted_no_waits_for_its_author_to_read_it(self):
        kit = self.posted()
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["unread"]), (True, "lena"), "not counted open, but not read yet")
        self.assertTrue(shown["said"]["waits"])
        self.assertEqual(self.merge(kit), "waits for lena to read your reply")

    def test_an_approval_after_the_reply_reads_it_and_one_before_does_not(self):
        before = self.posted(review(8, "lena", "APPROVED", "ok", at="2026-10-07T15:00:00Z"))
        self.assertEqual(self.card(before)["threads"][0]["unread"], "lena", "approved before your reply")
        after = self.posted(review(9, "lena", "APPROVED", "ok", at="2026-10-07T16:03:00Z"))
        self.assertIsNone(self.card(after)["threads"][0]["unread"])
        self.assertEqual(self.merge(after), rules.READY)
        other = self.posted(review(9, "sam", "APPROVED", "ok", at="2026-10-07T16:03:00Z"))
        self.assertEqual(self.card(other)["threads"][0]["unread"], "lena", "sam's approval is not lena's read")

    def test_the_author_resolving_or_replying_ends_the_wait(self):
        kit = self.posted()
        mine = dict(said(2, "me", NO), createdAt="2026-10-07T16:00:00Z")
        kit.github.answers[READ] = pr(dict(thread("T1", said(1, "lena", "x"), mine), isResolved=True))
        self.cards(kit, updated="2026-10-07T16:10:00Z")
        self.check(kit)
        self.assertIsNone(self.card(kit)["threads"][0]["unread"], "resolved")
        self.assertEqual(self.merge(kit), rules.READY)
        kit = self.posted()
        lena = dict(said(3, "lena", "Fine, then."), createdAt="2026-10-07T16:20:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), mine, lena))
        self.cards(kit, updated="2026-10-07T16:25:00Z")
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["unread"], shown["answered"]), (None, False), "read: her reply waits for a new word")
        self.assertEqual(self.merge(kit), "waits for 1 open comment")

    def test_the_author_saying_anything_on_the_pr_after_it_reads_it(self):
        kit = self.posted(conversation=[talk(7, "lena", "Fair enough, leave it.", at="2026-10-07T16:04:00Z")])
        self.assertIsNone(self.card(kit)["threads"][0]["unread"])
        early = self.posted(conversation=[talk(7, "lena", "Also, rename it.", at="2026-10-07T15:00:00Z")])
        self.assertEqual(self.card(early)["threads"][0]["unread"], "lena", "said before your reply")

    def test_it_waits_for_the_teammate_the_reply_answers(self):
        """lena opened the thread, sam said the last word before your reply: it waits for sam, and lena's approval
        does not read it for him."""
        both = thread("T1", said(1, "lena", "Wrap the save in a transaction."), said(3, "sam", "Or retry it."))
        kit = self.posted(review(9, "lena", "APPROVED", "ok", at="2026-10-07T16:03:00Z"), first=both)
        self.assertEqual(self.card(kit)["threads"][0]["unread"], "sam")
        self.assertEqual(self.merge(kit), "waits for sam to read your reply")

    def test_a_reply_posted_with_the_switch_on_still_waits_once_it_is_off(self):
        kit = self.posted()
        kit.settings_now["post_every_reply"] = {"on": False}
        self.assertEqual(self.card(kit)["threads"][0]["unread"], "lena", "the hold is kept with the post")

    def test_a_post_that_timed_out_keeps_its_wait_and_one_given_back_drops_it(self):
        kit = self.posted()
        words.unclaim(kit.state_dir, "api#12", "T1", unsure=True)
        self.assertTrue(words.of(kit.state_dir)["api#12"]["T1"]["waits"], "it may have landed")
        words.unclaim(kit.state_dir, "api#12", "T1")
        self.assertNotIn("waits", words.of(kit.state_dir)["api#12"]["T1"], "Post is back: nothing posted holds")

    def test_marked_on_the_card_it_waits_for_nobody(self):
        kit = self.posted()
        status, _ = kit.routes()[("POST", api.MARK)]({"repo": "api", "pr": 12, "id": "T1", "mark": "done"},
                                                     kit.state_dir)
        self.assertEqual(status, 200)
        self.assertEqual(self.merge(kit), rules.READY)

    def test_off_a_posted_reply_answers_the_comment_as_before(self):
        kit = self.posted(switch=False)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["unread"]), (True, None))
        self.assertNotIn("waits", shown["said"])
        self.assertEqual(self.merge(kit), rules.READY)

    def test_an_approving_reviews_note_holds_nothing(self):
        sam = review(8, "sam", "APPROVED", NOTE)
        kit = self.kit(pr(reviews=[sam]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, sam)
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "PRR_8", "not changed", reply="It was so before: the wait is new.")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "PRR_8"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["unread"]), (True, None))
        self.assertEqual(self.merge(kit), rules.READY)

    def test_the_read_keeps_each_teammates_latest_approval(self):
        reviews = [review(1, "lena", "APPROVED", "a", at="2026-10-07T10:00:00Z"),
                   review(2, "lena", "APPROVED", "b", at="2026-10-07T12:00:00Z"),
                   review(3, "lena", "CHANGES_REQUESTED", "c", at="2026-10-07T13:00:00Z"),
                   review(4, "me", "APPROVED", "d", at="2026-10-07T14:00:00Z"),
                   dict(review(5, "ci-bot[bot]", "APPROVED", "e", at="2026-10-07T14:00:00Z"))]
        self.assertEqual(read.approvals(reviews, "me"), {"lena": "2026-10-07T12:00:00Z"})


if __name__ == "__main__":
    unittest.main()
