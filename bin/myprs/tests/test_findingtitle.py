"""A private review's finding's title (bin/myprs/findingtitle.py): asked for in at most 8 words, kept as written,
the earlier one's when a pass gives none. Plain functions. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api  # noqa: E402

BEFORE = {"id": "f1", "title": "The retry never stops on a 400"}


class Title(unittest.TestCase):

    def test_its_own_title_is_kept_its_spaces_made_one(self):
        self.assertEqual(api.title_fields({"title": "  AC 3 not met:\n empty cap  still refused "}),
                         {"title": "AC 3 not met: empty cap still refused"})

    def test_none_given_the_earlier_one_s_else_none(self):
        self.assertEqual(api.title_fields({"title": ""}, BEFORE), {"title": BEFORE["title"]})
        self.assertEqual(api.title_fields({}, None), {}, "an older finding: the card shows its first sentence")
        self.assertEqual(api.title_fields({"title": "Leaks a handle"}, BEFORE), {"title": "Leaks a handle"})

    def test_a_longer_one_is_kept_as_written(self):
        """The accepted picture's own titles have up to 10 words: the 8 are asked for, not refused."""
        title = "AC 3 is not met: an empty cap is still refused"
        self.assertEqual(api.title_fields({"file": "src/retry.py", "title": title}), {"title": title})
        self.assertEqual(len(api.title_fields({"title": "word " * 100})["title"]), 199, "a runaway one: 200 characters")

    def test_the_findings_file_part_asks_for_it(self):
        self.assertIn('"title": its point in at most 8 words, the point first', api.TITLE_FILE_PART)


if __name__ == "__main__":
    unittest.main()
