"""A repo's per-PR reads in one GraphQL query (bin/prbatch.py): the query, the shapes it gives back, and the look's use of
them (bin/reviews/passmark.py asks no REST call for what the batch holds). Plain functions: no sandbox."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import cardread  # noqa: E402
import prbatch  # noqa: E402
from reviews import passmark  # noqa: E402

REPO = {"host": "github.com", "repo": "acme/api", "me": "me"}


def node(**more):
    return dict({"reviews": {"pageInfo": {"hasPreviousPage": False}, "nodes": []},
                 "comments": {"pageInfo": {"hasPreviousPage": False}, "nodes": []}}, **more)


class Query(unittest.TestCase):
    def test_the_query_is_balanced_and_asks_each_pr_under_its_alias(self):
        text = prbatch.query([7, 8])
        self.assertEqual(text.count("{"), text.count("}"))
        self.assertEqual(text.count("("), text.count(")"))
        self.assertEqual([text.count(f"pr{n}: pullRequest(number: {n})") for n in (7, 8)], [1, 1])
        for words in ("statusCheckRollup", "headRefOid", "reviews(last: 100)", "comments(last: 100)"):
            self.assertEqual(text.count(words), 2, words)

    def test_it_asks_for_no_connection_under_each_review_or_thread(self):
        """Each one multiplies the query's cost against GitHub's GraphQL limit by a hundred: every check spends it."""
        text = prbatch.query([7])
        self.assertNotIn("reviewThreads", text)
        self.assertNotIn("totalCount }", text.split("reviews(last: 100)")[1], "no count of a review's comments")

    def test_25_prs_are_three_queries_of_ten_at_most(self):
        asked = []

        def gh(host, *args, **more):
            asked.append(args[3])
            return {"data": {"repository": {f"pr{n}": node() for n in range(100) if f"pr{n}:" in args[3]}}}
        with mock.patch.object(cardread, "gh", gh):
            found = prbatch.read(REPO, list(range(25)))
        self.assertEqual((sorted(found), sorted(query.count("pullRequest(number") for query in asked)),
                          (list(range(25)), [5, 10, 10]))

    def test_a_pr_it_does_not_answer_is_left_out(self):
        with mock.patch.object(cardread, "gh", lambda *a, **k: {"data": {"repository": {"pr1": node(), "pr2": None}}}):
            self.assertEqual(sorted(prbatch.read(REPO, [1, 2, 3])), [1])


class Shapes(unittest.TestCase):
    def test_reviews_look_as_rest_gave_them(self):
        found = node(reviews={"pageInfo": {"hasPreviousPage": False}, "nodes": [
            {"databaseId": 5, "state": "APPROVED", "body": None, "submittedAt": "2026-10-20T10:00:00Z",
             "author": {"__typename": "User", "login": "lena"}, "commit": {"oid": "abc"}},
            {"databaseId": 6, "state": "COMMENTED", "body": "hm", "submittedAt": None, "author": None, "commit": None}]})
        self.assertEqual(prbatch.reviews(found), [
            {"id": 5, "user": {"login": "lena"}, "state": "APPROVED", "body": "", "submitted_at": "2026-10-20T10:00:00Z",
             "commit_id": "abc"},
            {"id": 6, "user": {"login": "ghost"}, "state": "COMMENTED", "body": "hm", "submitted_at": None,
             "commit_id": None}])

    def test_an_app_is_named_with_its_bot_as_rest_names_it(self):
        """GraphQL says "copilot-pull-request-reviewer", REST "copilot-pull-request-reviewer[bot]": a line of news that
        names one must not change its words with the way it was read."""
        bot = {"__typename": "Bot", "login": "copilot-pull-request-reviewer"}
        found = node(reviews={"pageInfo": {"hasPreviousPage": False}, "nodes": [
            {"databaseId": 5, "state": "COMMENTED", "body": "x", "submittedAt": None, "author": bot, "commit": None}]},
            comments={"pageInfo": {"hasPreviousPage": False}, "nodes": [{"author": bot, "createdAt": "2026-10-20T10:00:00Z"}]})
        self.assertEqual(prbatch.reviews(found)[0]["user"], {"login": "copilot-pull-request-reviewer[bot]"})
        self.assertEqual(prbatch.comments(found)[0]["user"], {"login": "copilot-pull-request-reviewer[bot]"})

    def test_what_is_cut_short_is_none_so_the_pr_is_read_on_its_own(self):
        more = {"pageInfo": {"hasPreviousPage": True}, "nodes": []}
        cut = node(reviews=more, comments=more)
        self.assertEqual((prbatch.reviews(cut), prbatch.comments(cut)), (None, None))
        self.assertEqual((prbatch.reviews(None), prbatch.comments({})), (None, None))

    def test_comments_and_the_checks_part_with_its_head(self):
        found = node(comments={"pageInfo": {"hasPreviousPage": False}, "nodes": [
            {"author": {"__typename": "User", "login": "lena"}, "createdAt": "2026-10-20T10:00:00Z"}]},
            commits={"totalCount": 2, "nodes": []}, headRefOid="abc")
        self.assertEqual(prbatch.comments(found), [{"user": {"login": "lena"}, "created_at": "2026-10-20T10:00:00Z"}])
        self.assertEqual(prbatch.checks({3: found, 4: node()}), {3: {"commits": {"totalCount": 2, "nodes": []}, "headRefOid": "abc"}})


class Marks(unittest.TestCase):
    """others_since with a batch's comments asks GitHub for no comment."""

    def refuse(self, *args):
        raise AssertionError(f"asked GitHub: {args}")

    def test_a_reply_in_the_conversation_and_one_under_a_line_of_code_name_who_wrote_them(self):
        seen = {"at": "2026-10-20T09:00:00Z"}
        reviews = [{"id": 1, "user": {"login": "mia"}, "state": "COMMENTED", "body": "", "submitted_at": "2026-10-20T10:00:00Z"}]
        comments = [{"user": {"login": "lena"}, "created_at": "2026-10-20T09:30:00Z"},
                    {"user": {"login": "me"}, "created_at": "2026-10-20T09:40:00Z"},
                    {"user": {"login": "old"}, "created_at": "2026-10-20T08:00:00Z"}]
        self.assertEqual(passmark.others_since(self.refuse, REPO, 7, seen, reviews, {}, comments), ["lena", "mia"])

    def test_without_a_batch_the_comments_are_asked_as_before(self):
        asked = []
        passmark.others_since(lambda host, api, path: asked.append(path) or [], REPO, 7, {"at": "2026-10-20T09:00:00Z"}, [], {})
        self.assertEqual([path.split("?")[0] for path in asked], ["repos/acme/api/issues/7/comments", "repos/acme/api/pulls/7/comments"])


if __name__ == "__main__":
    unittest.main()
