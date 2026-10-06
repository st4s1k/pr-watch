"""What the watcher saw on a PR of yours since its last private review (bin/selfnews.py, moved out of
bin/selfreview.py so that file stays within the 400 lines of a new file): a new PR, a push and an edit of the title or
description are news once each, and the cards' question records nothing. No sandbox: plain functions, a temporary
folder."""
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
OLD, NEW = "3b57126" + "3" * 33, "4440000" + "4" * 33


class News(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "repos": [API]}
        os.makedirs(selfreview.folder(self.config, "api"))

    def reviewed(self, **record):
        prwatch.write_json(selfreview.record_path(self.config, "api", 5),
                           dict({"repo": "api", "pr": 5, "head": OLD, "findings": []}, **record))

    def test_a_pr_never_reviewed_here_is_new_once_per_head(self):
        self.assertEqual(selfnews.unseen(self.config, "api", 5, OLD), "new")
        self.assertFalse(os.path.exists(selfnews.seen_path(self.config, "api", 5)),
                         "the cards' question records nothing")
        self.assertEqual(selfnews.news(self.config, API, 5, OLD), "new")
        self.assertIsNone(selfnews.news(self.config, API, 5, OLD), "once per head")
        self.assertIsNone(selfnews.unseen(self.config, "api", 5, OLD))
        self.assertEqual(selfnews.news(self.config, API, 5, NEW), "new", "a new head, still never reviewed here")

    def test_a_push_after_a_review_is_news_once(self):
        self.reviewed(text="t1")
        self.assertIsNone(selfnews.news(self.config, API, 5, OLD, "t1"), "the head reviewed")
        self.assertEqual(selfnews.unseen(self.config, "api", 5, NEW), "pushed")
        self.assertEqual(selfnews.news(self.config, API, 5, NEW, "t1"), "pushed")
        self.assertEqual(selfreview.read(self.config, "api", 5)["pushSeen"], NEW)
        self.assertIsNone(selfnews.news(self.config, API, 5, NEW, "t1"), "once per head")
        self.assertIsNone(selfnews.unseen(self.config, "api", 5, NEW))

    def test_an_edit_of_the_text_at_the_head_reviewed_is_news_once_and_editing_it_back_is_none(self):
        self.reviewed(text="t1")
        self.assertEqual(selfnews.news(self.config, API, 5, OLD, "t2"), "edited")
        self.assertIsNone(selfnews.news(self.config, API, 5, OLD, "t2"), "once per text")
        self.assertIsNone(selfnews.news(self.config, API, 5, OLD, "t1"))
        self.assertNotIn("textSeen", selfreview.read(self.config, "api", 5), "edited back to the text reviewed")

    def test_a_record_from_before_the_hash_takes_the_text_unchanged(self):
        self.reviewed()
        self.assertIsNone(selfnews.news(self.config, API, 5, OLD, "t1"))
        self.assertEqual(selfreview.read(self.config, "api", 5)["text"], "t1")


if __name__ == "__main__":
    unittest.main()
