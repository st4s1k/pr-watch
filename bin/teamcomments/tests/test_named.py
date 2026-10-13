"""Which teammate's comment your reply in a PR's conversation answers (named.py): only the one it names, by its link,
its quote or its author's @login; a reply that names nothing answers only the comment just before it. Post links and
quotes the comment it answers, so a second drafted reply still posts. Item: "Your reply in a PR's conversation answers
only the teammate's comment it names, not every comment before it" (the maintainer, 2026-10-13: a reply answers only
the comment it names). Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from teamcomments import api, conversation, read  # noqa: E402
from teamcomments.tests.fixtures import FRESH, READ, TALK, Fixture, no_line_on_github, pr, review, talk  # noqa: E402

LENA = talk(7, "lena", "Rename the flag: it reads as a count.", at="2026-10-07T14:05:00Z")
SAM = talk(8, "sam", "Add a test for the empty list.", at="2026-10-07T14:06:00Z")
LATER = "2026-10-07T14:10:00Z"                         # your reply, after both
TO_LENA = "> [lena](https://github.com/acme/api/pull/12#issuecomment-7): Rename the flag: it reads as a count.\n\n"


def mine(number, text, at=LATER):
    return talk(number, "me", text, at=at)


class Named(Fixture, unittest.TestCase):

    def shown(self, *comments):
        """The card's threads after a check that read PR #12 with these comments in its conversation: (label,
        answered, who wrote each comment under it)."""
        kit = self.kit(pr(comments=list(comments)))
        self.cards(kit)
        self.check(kit)
        return [(one["label"], one["replied"], [said["by"] for said in one["comments"]])
                for one in self.card(kit)["threads"]], kit

    def test_a_reply_quoting_the_first_of_two_comments_answers_that_one_and_the_second_stays_open(self):
        shown, kit = self.shown(LENA, SAM, mine(9, "> Rename the flag: it reads as a count.\n\nRenamed it to retries."))
        self.assertEqual(shown, [("c7", True, ["lena", "me"]), ("c8", False, ["sam"])])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c8"], "Auto-push waits for sam's")
        self.assertEqual([one["label"] for one in api.take(kit.state_dir, "api", 12)], ["c8"], "only sam's told")

    def test_an_at_login_reply_answers_that_authors_latest_comment(self):
        again = talk(9, "lena", "And the default looks high.", at="2026-10-07T14:07:00Z")
        shown, _ = self.shown(LENA, SAM, again, mine(10, "@lena lowered it to 3."))
        self.assertEqual(shown, [("c7", False, ["lena"]), ("c8", False, ["sam"]), ("c9", True, ["lena", "me"])])

    def test_a_plain_reply_answers_only_the_comment_just_before_it(self):
        shown, _ = self.shown(LENA, SAM, mine(9, "Added the test."))
        self.assertEqual(shown, [("c7", False, ["lena"]), ("c8", True, ["sam", "me"])])

    def test_a_reply_naming_someone_who_said_nothing_answers_none(self):
        shown, _ = self.shown(LENA, SAM, mine(9, "@kim can you take a look at the retries?"))
        self.assertEqual(shown, [("c7", False, ["lena"]), ("c8", False, ["sam"])], "both stay open")

    def test_an_at_in_code_is_no_login(self):
        shown, _ = self.shown(LENA, SAM, mine(9, "Added `@Transactional` to the service."))
        self.assertEqual(shown, [("c7", False, ["lena"]), ("c8", True, ["sam", "me"])], "a plain reply")

    def test_a_link_outranks_a_quote(self):
        both = mine(9, "> Add a test for the empty list.\n\nNext. Renamed, as "
                       "https://github.com/acme/api/pull/12#issuecomment-7 asked.")
        shown, _ = self.shown(LENA, SAM, both)
        self.assertEqual(shown, [("c7", True, ["lena", "me"]), ("c8", False, ["sam"])])

    def test_a_quote_names_the_comment_that_said_it_not_one_that_quoted_it(self):
        agreed = talk(8, "sam", "> Rename the flag: it reads as a count.\n\nAgreed, and add a test.",
                      at="2026-10-07T14:06:00Z")
        shown, _ = self.shown(LENA, agreed, mine(9, "> Rename the flag: it reads as a count.\n\nRenamed it."))
        self.assertEqual(shown, [("c7", True, ["lena", "me"]), ("c8", False, ["sam"])])

    def test_a_link_in_a_quote_of_a_quote_is_someone_elses(self):
        """sam quoted your Post's reply to lena; you quote sam: the link to lena's comment is in sam's quote."""
        quoting = talk(10, "sam", "> " + TO_LENA.replace("\n\n", "\n> ") + "Renamed it.\n\nWhy retries?",
                       at="2026-10-07T14:11:00Z")
        hand = mine(11, "> > " + TO_LENA.split("\n")[0][2:] + "\n> Why retries?\n\nIt counts the tries left.",
                    at="2026-10-07T14:12:00Z")
        shown, _ = self.shown(LENA, quoting, hand)
        self.assertEqual(shown, [("c7", False, ["lena"]), ("c10", True, ["sam", "me"])])

    def test_a_link_names_its_comment_and_a_quote_outranks_an_at_login(self):
        link = mine(9, "Renamed it: https://github.com/acme/api/pull/12#issuecomment-7")
        quote = mine(10, "> Add a test for the empty list.\n\nAdded. @lena, the flag is next.",
                     at="2026-10-07T14:11:00Z")
        shown, _ = self.shown(LENA, SAM, link, quote)
        self.assertEqual(shown, [("c7", True, ["lena", "me"]), ("c8", True, ["sam", "me"])],
                         "each reply under its own comment only")

    def test_a_pr_read_when_a_reply_answered_every_comment_before_it_is_read_once_more(self):
        """A record of the shape before keeps both comments answered by one plain reply; its updated time may never
        move again."""
        kit = self.kit(pr(comments=[LENA, SAM, mine(9, "Added the test.")]))
        files.write_json(read.path(kit.state_dir), {"api#12": {
            "updatedAt": "2026-10-07T15:00:00Z", "readAt": "2026-10-07T15:02:00Z", "shape": 2,
            "changesRequested": [], "threads": []}})
        self.cards(kit)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1, "read once after the update")
        self.assertEqual([(one["label"], one["replied"]) for one in self.card(kit)["threads"]],
                         [("c7", False), ("c8", True)])

    def test_posts_link_names_its_comment_when_a_later_one_starts_with_the_same_words(self):
        """A quote alone fits the latest comment with those words: the link names the one it was drafted for."""
        first = talk(7, "lena", "A few things:\n- rename the flag", at="2026-10-07T14:05:00Z")
        second = talk(8, "sam", "A few things:\n- add a test", at="2026-10-07T14:06:00Z")
        posted = mine(9, "> [lena](https://github.com/acme/api/pull/12#issuecomment-7): A few things:\n\nRenamed it.")
        shown, _ = self.shown(first, second, posted)
        self.assertEqual(shown, [("c7", True, ["lena", "me"]), ("c8", False, ["sam"])])

    # ---------- Post: the reply names its comment ----------

    def test_post_quotes_its_comment_so_a_second_drafted_reply_still_posts(self):
        """The bug's shape: two comments in the conversation, a reply drafted for each. The first Post answered both,
        so the second was refused: "a reply of yours is there already"."""
        kit = self.kit(pr(comments=[LENA, SAM]))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "IC_7", "fixed", reply="Renamed it to retries.")
        self.said_by_session(kit, "IC_8", "not changed", reply="The empty list has its test in db_test.py.")
        handler = kit.routes()[("POST", api.POST)]
        no_line_on_github(kit, LENA, LENA, SAM)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0], 200)
        first = mine(9, TO_LENA + "Renamed it to retries.", at="2026-10-07T16:00:01Z")
        no_line_on_github(kit, SAM, LENA, SAM, first)
        status, answer = handler({"repo": "api", "pr": 12, "id": "IC_8"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        self.assertEqual([words[-1] for _, words, _ in kit.github.calls if words[:4] == TALK],
                         ["body=" + TO_LENA + "Renamed it to retries.",
                          "body=> [sam](https://github.com/acme/api/pull/12#issuecomment-8): Add a test for the empty "
                          "list.\n\nThe empty list has its test in db_test.py."],
                         "each after its comment's link and quote")

    def test_post_reads_the_prs_reviews_again_so_a_reply_to_a_review_leaves_the_comment_open(self):
        """Your plain reply after kim's review answers the review: the read just before Post takes the PR's reviews
        too, or the reply would seem to answer lena's comment and her Post be refused."""
        kim = review(10, "kim", "COMMENTED", "The retry loop never stops: cap it at three tries.")
        capped = mine(11, "Capped at three.")
        kit = self.kit(pr(comments=[LENA, capped], reviews=[kim]))
        self.cards(kit)
        self.check(kit)
        self.assertEqual([(one["label"], one["replied"]) for one in self.card(kit)["threads"]],
                         [("c7", False), ("c10", True)])
        kit.github.answers[TALK] = {"id": 99}
        self.said_by_session(kit, "IC_7", "fixed", reply="Renamed it to retries.")
        no_line_on_github(kit, LENA, LENA, capped, reviews=[kim])
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        [asked] = [words for _, words, _ in kit.github.calls if words[:len(FRESH)] == FRESH]
        self.assertIn(conversation.REVIEWS, asked[len(FRESH) - 1], "the read asks for the PR's reviews")

    def test_a_draft_that_links_its_comment_goes_as_drafted(self):
        kit = self.kit(pr(comments=[LENA, SAM]))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[TALK] = {"id": 99}
        draft = "It is a count, as https://github.com/acme/api/pull/12#issuecomment-7 says: the retries left."
        self.said_by_session(kit, "IC_7", "not changed", reply=draft)
        no_line_on_github(kit, LENA, LENA, SAM)
        self.assertEqual(kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0],
                         200)
        self.assertEqual([words[-1] for _, words, _ in kit.github.calls if words[:4] == TALK], [f"body={draft}"])

    def test_a_post_that_timed_out_and_landed_stays_posted_after_the_comment_was_edited(self):
        """The next read finds your reply as Post sent it, link and quote first, under lena's comment that she edited
        meanwhile: it landed, so Post does not come back to post it twice."""
        kit = self.kit(pr(comments=[LENA]))
        self.cards(kit)
        self.check(kit)
        no_line_on_github(kit, LENA)
        kit.github.answers[TALK] = RuntimeError("gh api: timed out after 30 s")
        self.said_by_session(kit, "IC_7", "not changed", reply="It stays as it is.")
        self.assertEqual(kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "IC_7"}, kit.state_dir)[0],
                         504)
        landed = mine(9, TO_LENA + "It stays as it is.", at="2026-10-07T16:00:30Z")
        kit.github.answers[READ] = pr(comments=[dict(LENA, body="Rename the flag: retries reads better."), landed])
        kit.clock.move(minutes=1)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["replied"], "posted" in shown["said"], "unsure" in shown["said"]), (True, True, False))


if __name__ == "__main__":
    unittest.main()
