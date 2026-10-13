"""The teammates' comments feature alone, on the test kit: a teammate's comment in your PR's conversation, and a
review's own text, each a finding under From reviewers like a line comment (conversation.py): its text whole, your
reply after it answering it, Done closing it here, told to your session once, and Post putting its reply in the
conversation. Left out: yours, a bot's, PR Watch's own posts, a review that says only a few words. Item: "A teammate's
comment in your PR's conversation, and a review's own text, show under From reviewers like a line comment" (the
maintainer, on a PR whose card showed nothing: "my pr doesn't see the comment posted"). Seconds: no install, no
dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
import mergefacts  # noqa: E402
from core import files  # noqa: E402
from teamcomments import api, read  # noqa: E402
from teamcomments.tests.fixtures import READ, TALK, Fixture, no_line_on_github, pr, review, talk  # noqa: E402

# one comment with three numbered points, each with its place and its fix, and an example past 4000 characters
POINTS = "\n".join(["1. OrderError joins strings for its message. Where: OrderError.java:18. Fix: String.format.",
                    "2. Limits has a public constructor. Where: Limits.java:9. Fix: make it private, add of().",
                    "3. The reason codes are bare strings. Where: Reasons.java:4. Fix: make them an enum.", "```java"]
                   + [f"    // line {n} of the example the comment gives" for n in range(120)] + ["```"])
REBASED = "Rebased on main 1a2b3c4: new head 9f8e7d6 (was 1234567).\nThe changes are the same; only the base moved."
NOTE = "Small comment, it was this way before, just without the wait for the event."   # an approval's note


def read_before(kit, **shape):
    """PR #12 as an earlier check read it, at the updated time the cards still say (fixtures' cards()): nothing open,
    no change request, and `shape` as that read gave it (none by a release before the mark)."""
    files.write_json(read.path(kit.state_dir), {"api#12": dict({
        "updatedAt": "2026-10-07T15:00:00Z", "readAt": "2026-10-07T15:02:00Z", "changesRequested": [], "threads": []},
        **shape)})


class Conversation(Fixture, unittest.TestCase):

    def test_a_long_comment_in_the_conversation_is_one_finding_whole_and_a_short_review_none(self):
        """The bug's shape: one comment in the conversation with three numbered points, and a review whose text is
        only "check comments", no thread on a line. The card showed nothing and Auto-fix told nothing."""
        self.assertGreater(len(POINTS), 4000)
        kit = self.kit(pr(comments=[talk(7, "lena", POINTS)],
                          reviews=[review(8, "lena", "COMMENTED", "check comments")]))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["kind"], shown["by"], shown["label"], api.place(shown), shown["url"]),
                         ("conversation", "lena", "c7", "in the conversation",
                          "https://github.com/acme/api/pull/12#issuecomment-7"))
        self.assertEqual((shown["answered"], shown["resolved"], shown["mark"], shown["path"], shown["line"]),
                         (False, False, None, None, None), "open, counted with the others")
        self.assertEqual([(one["by"], one["text"]) for one in shown["comments"]], [("lena", POINTS)], "its text whole")
        self.assertEqual(self.card(kit)["changesRequested"], [])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c7"], "Auto-push waits for it")

    def test_a_review_whose_text_says_more_than_a_few_words_is_one_finding(self):
        kit = self.kit(pr(reviews=[review(8, "sam", "COMMENTED", "The retry loop never stops: cap it at three tries."),
                                   review(9, "kim", "APPROVED", "LGTM, nice work!"),
                                   review(10, "lena", "DISMISSED", "This needs a test for the empty list first."),
                                   review(11, "lena", "PENDING", "Draft: the names here could be clearer.")]))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["kind"], shown["by"], shown["label"], api.place(shown), api.where_is(shown)),
                         ("review", "sam", "c8", "in a review", "in a review"))
        self.assertEqual(shown["comments"][0]["text"], "The retry loop never stops: cap it at three tries.")

    def test_your_reply_after_it_answers_it_and_a_rebase_comment_does_not(self):
        lena = talk(7, "lena", "Rename the flag: it reads as a count.", at="2026-10-07T14:05:00Z")
        before = talk(6, "me", "Ready for a look.", at="2026-10-07T14:00:00Z")
        rebased = talk(8, "me", REBASED, at="2026-10-07T14:10:00Z")
        kit = self.kit(pr(comments=[before, lena, rebased]))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertFalse(shown["answered"], "your comment before it and a rebase's after it answer nothing")
        self.assertEqual([(one["label"], one["kind"]) for one in api.take(kit.state_dir, "api", 12)],
                         [("c7", "conversation")], "told once")
        reply = talk(9, "me", "Renamed it to retries.", at="2026-10-07T14:20:00Z")
        later = talk(10, "lena", "Also the default looks high.", at="2026-10-07T14:30:00Z")
        kit.github.answers[READ] = pr(comments=[before, lena, rebased, reply, later])
        self.cards(kit, updated="2026-10-07T14:31:00Z")
        self.check(kit)
        [answered, new] = self.card(kit)["threads"]
        self.assertEqual((answered["label"], answered["answered"], [one["by"] for one in answered["comments"]]),
                         ("c7", True, ["lena", "me"]), "answered, waits for lena: your reply under it")
        self.assertEqual((new["label"], new["answered"]), ("c10", False), "their next comment is a finding of its own")
        self.assertEqual([one["label"] for one in api.take(kit.state_dir, "api", 12)], ["c10"], "only the new one")

    def test_done_or_not_relevant_closes_it_here_as_github_cannot_resolve_it(self):
        kit = self.kit(pr(comments=[talk(7, "lena", "Rename the flag."), talk(8, "sam", "Add a test for it.")]))
        self.cards(kit)
        self.check(kit)
        handler = kit.routes()[("POST", api.MARK)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_7", "mark": "done"}, kit.state_dir)[0], 200)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_8", "mark": "not relevant"}, kit.state_dir)[0],
                         200)
        self.assertEqual([one["mark"] for one in self.card(kit)["threads"]], ["done", "not relevant"])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], [], "nothing waits on them")
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "nothing told")

    def test_yours_a_bots_a_hidden_one_and_pr_watchs_own_posts_give_none(self):
        """A teammate's PR Watch posts in their name: its triage note, failing checks, rebase comment, lock and its
        pass's verdict review are no say of theirs. An approval's thanks run longer than "LGTM"."""
        kit = self.kit(pr(comments=[talk(1, "coverage", "Coverage went down by 2 % in this PR.", kind="Bot"),
                                    talk(2, "deploy[bot]", "The preview of this PR is up and running."),
                                    talk(3, "me", "Note to the reviewers: the tests take long."),
                                    talk(4, "lena", "**Triage — head `abc1234`.** Nothing outstanding in the code."),
                                    talk(5, "sam", "<!-- pr-watch:failing-checks-comment -->\n**Failing**: build."),
                                    talk(6, "sam", REBASED),
                                    dict(talk(9, "kim", "Off topic: lunch at noon, who is in?"), isMinimized=True)],
                          reviews=[review(7, "sam", "CHANGES_REQUESTED", "**Reviewing** · step 4 of 6 · Find"),
                                   review(8, "me", "COMMENTED", "Self review: the names still need some work."),
                                   review(10, "sam", "COMMENTED", "Reviewed: 3 comments, nothing blocking from me."),
                                   review(11, "lena", "COMMENTED",
                                          "Reviewed: nothing outstanding, ready for approval."),
                                   review(12, "kim", "APPROVED", "Looks good to me, thanks a lot!")]))
        self.cards(kit)
        self.check(kit)
        self.assertIsNone(self.card(kit), "nothing to show, no change request")

    def test_a_quiet_pr_with_only_a_comment_on_no_line_is_not_read_again(self):
        """A new comment or review moves the PR's updated time: no read every 10 min for one left open."""
        kit = self.kit(pr(comments=[talk(7, "lena", "Rename the flag.")]))
        self.cards(kit)
        self.check(kit)
        kit.clock.move(minutes=30)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1)

    def test_a_pr_read_before_the_conversation_was_read_is_read_once_and_shows_its_comment(self):
        """The bug's shape: a teammate's comment in the conversation made just before an update to v1.161.1, the PR
        read by the version before (no shape), its updated time unmoved since. It was never read again, so the card
        never showed the comment and Auto-fix never told it."""
        kit = self.kit(pr(comments=[talk(7, "lena", POINTS)]))
        read_before(kit)
        self.cards(kit)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1, "read once after the update")
        self.assertEqual([(one["label"], one["kind"], one["by"]) for one in self.card(kit)["threads"]],
                         [("c7", "conversation", "lena")])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c7"], "Auto-push waits for it")
        kit.clock.move(minutes=30)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1, "then only when its updated time moves")

    def test_a_pr_read_in_this_shape_whose_time_did_not_move_is_not_read_again(self):
        kit = self.kit(pr(comments=[talk(7, "lena", POINTS)]))
        read_before(kit, shape=read.SHAPE)
        self.cards(kit)
        self.check(kit)
        self.assertEqual(self.reads(kit), [])
        self.assertIsNone(self.card(kit), "nothing open as read")

    # ---------- Post: its reply in the conversation ----------

    def test_post_puts_the_reply_in_the_conversation_once(self):
        lena = talk(7, "lena", "Rename the flag.")
        kit = self.kit(pr(comments=[lena]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, lena)
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "IC_7", "fixed", reply="Renamed it to retries.")
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        self.assertEqual([words for _, words, _ in kit.github.calls if words[:4] == TALK],
                         [TALK + ("-f", "body=> [lena](https://github.com/acme/api/pull/12#issuecomment-7): "
                                        "Rename the flag.\n\nRenamed it to retries.")],
                         "the draft after the comment's link and quote, in the conversation")
        self.assertEqual(self.writes(kit), [], "no thread to reply in")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0], 409, "once")
        self.assertTrue(self.card(kit)["threads"][0]["answered"], "posted: answered at once")

    def test_a_reply_of_yours_in_the_conversation_since_the_last_read_is_not_posted_again(self):
        lena = talk(7, "lena", "Rename the flag.")
        kit = self.kit(pr(comments=[lena]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, lena, lena, talk(9, "me", "Renamed it.", at="2026-10-07T15:00:00Z"))
        self.said_by_session(kit, "IC_7", "not changed", reply="It stays as it is.")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)
        self.assertEqual(status, 409)
        self.assertIn("a reply of yours is there already", answer["message"])
        self.assertEqual([words for _, words, _ in kit.github.calls if words[:4] == TALK], [], "nothing posted")
        self.assertTrue(self.card(kit)["threads"][0]["answered"], "as GitHub has it now")

    def test_post_on_a_review_s_text_reads_the_review_again_and_replies_in_the_conversation(self):
        sam = review(8, "sam", "COMMENTED", "The retry loop never stops: cap it at three tries.")
        kit = self.kit(pr(reviews=[sam]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, sam)
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "PRR_8", "fixed", reply="Capped at three.")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "PRR_8"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        self.assertEqual([words for _, words, _ in kit.github.calls if words[:4] == TALK],
                         [TALK + ("-f", "body=> [sam](https://github.com/acme/api/pull/12#pullrequestreview-8): "
                                        "The retry loop never stops: cap it at three tries.\n\nCapped at three.")],
                         "the draft after the review's link and quote")

    def test_a_post_that_may_have_landed_is_settled_by_the_next_check_on_a_quiet_pr(self):
        """A comment on no line is not read every 10 min: a PR with a post that timed out is read at each check until
        a read settles it, so Post comes back when it did not land."""
        lena = talk(7, "lena", "Rename the flag.")
        kit = self.kit(pr(comments=[lena]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, lena)
        kit.github.answers[TALK] = RuntimeError("gh api: timed out after 30 s")
        self.said_by_session(kit, "IC_7", "not changed", reply="It stays as it is.")
        handler = kit.routes()[("POST", api.POST)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0], 504)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0], 409, "not posted again")
        kit.clock.move(minutes=1)
        self.check(kit)                                   # the cards' updated time did not move
        self.assertEqual(len([words for words in self.reads(kit) if "number=12" in words]), 2,
                         "the PR read again all the same")
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], "posted" in shown["said"]), (False, False),
                         "it did not land: Post is back")


class ApprovingNote(Fixture, unittest.TestCase):
    """An approving review's note your session said "not changed" is settled by that word: it has no thread, so GitHub
    cannot resolve it and no reply goes under it. Item: "An approving review's note that your session left unchanged
    no longer holds Merge" (the maintainer, on a card that said "Merge waits for 1 open comment": "I don't
    understand why this is stuck")."""

    def merge_waits_for(self, kit):
        """The open comments Merge waits for, as it counts them on the card (bin/mergefacts.py)."""
        return mergefacts.of({"head": "h1"}, None, [], self.card(kit), False, False)["comments"]

    def test_an_approving_note_said_not_changed_is_settled_and_merge_does_not_wait(self):
        kit = self.kit(pr(reviews=[review(8, "sam", "APPROVED", NOTE)]))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "PRR_8", "not changed", why="it asks nothing beyond c14941")
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["noted"], shown["replied"]), (True, True, False),
                         "settled by the word, no reply of yours")
        self.assertEqual(shown["said"]["why"], "it asks nothing beyond c14941", "its why shows")
        self.assertEqual(self.merge_waits_for(kit), 0)
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], [], "it waits for nobody")
        self.assertEqual(api.calls(kit.state_dir, "api", 12), [], "nothing goes to you")

    def test_with_a_reply_drafted_post_still_posts_it(self):
        sam = review(8, "sam", "APPROVED", NOTE)
        kit = self.kit(pr(reviews=[sam]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, sam)
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "PRR_8", "not changed", reply="It was so before: the wait is new.")
        self.assertEqual(self.merge_waits_for(kit), 0, "settled before the Post")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "PRR_8"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["noted"]), (True, False), "posted: answered, waits for sam")

    def test_the_same_note_with_no_word_waits_for_your_session(self):
        kit = self.kit(pr(reviews=[review(8, "sam", "APPROVED", NOTE)]))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["noted"]), (False, False))
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c8"])
        self.assertEqual(self.merge_waits_for(kit), 1)

    def test_a_note_that_asks_for_changes_or_only_comments_said_not_changed_stays_open(self):
        for state in ("CHANGES_REQUESTED", "COMMENTED"):
            with self.subTest(state=state):
                kit = self.kit(pr(reviews=[review(8, "sam", state, NOTE)]))
                self.cards(kit)
                self.check(kit)
                self.said_by_session(kit, "PRR_8", "not changed")
                [shown] = self.card(kit)["threads"]
                self.assertEqual((shown["answered"], shown["noted"]), (False, False), "open for your Post or mark")
                self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], [], "settled for Auto-push")
                self.assertEqual(self.merge_waits_for(kit), 1)

    def test_a_pr_read_before_a_review_said_it_approves_is_read_once(self):
        """A record of shape 3 has its approving notes with no word of their approval: read once again."""
        kit = self.kit(pr(reviews=[review(8, "sam", "APPROVED", NOTE)]))
        read_before(kit, shape=3)
        self.cards(kit)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1)
        self.assertTrue(self.card(kit)["threads"][0]["approved"])


if __name__ == "__main__":
    unittest.main()
