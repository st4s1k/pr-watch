"""bin/eventnews.py: which of a check's lines is news. A resolved-comments line is news only when someone new
resolved."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import eventnews  # noqa: E402


class News(unittest.TestCase):

    def test_more_comments_resolved_by_the_same_people_is_not_news(self):
        one = eventnews.news("PR 12 (40 lines): lena resolved your comment on a.py")
        more = eventnews.news("PR 12 (40 lines): lena resolved 2 of your comments")
        self.assertEqual(one, more)
        self.assertEqual(more, "PR 12 resolved by lena")

    def test_someone_new_resolving_is_news(self):
        self.assertNotEqual(eventnews.news("PR 12 (40 lines): lena resolved 2 of your comments"),
                            eventnews.news("PR 12 (40 lines): lena, sam resolved 2 of your comments"))

    def test_any_other_line_is_itself(self):
        line = "PR 12 (40 lines): pushed"
        self.assertEqual(eventnews.news(line), line)


if __name__ == "__main__":
    unittest.main()
