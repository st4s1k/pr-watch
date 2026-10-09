"""The ids of a private review's findings (bin/myprs/findingids.py): the highest number the record has, open or fixed,
so a new finding never takes a fixed one's id. Plain functions. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api  # noqa: E402

OPEN, FIXED = {"id": "f1", "problem": "The retry never stops."}, {"id": "f2", "problem": "The pool has no bound."}


class LastId(unittest.TestCase):

    def test_counts_the_open_and_the_fixed(self):
        self.assertEqual(api.last_id({"findings": [OPEN], "fixed": [FIXED]}), 2, "f2, fixed, is the highest")
        self.assertEqual(api.last_id({"findings": [dict(OPEN, id="f12")], "fixed": [FIXED]}), 12, "a number, not text")

    def test_none_is_zero(self):
        self.assertEqual(api.last_id({}), 0)
        self.assertEqual(api.last_id({"findings": None, "fixed": None}), 0)

    def test_an_id_that_is_not_one_counts_nothing(self):
        record = {"findings": [dict(OPEN, id="x9"), "f7", dict(OPEN, id=None), dict(OPEN, id=8)],
                  "fixed": [dict(FIXED, id="f"), dict(FIXED, id="f3a")]}
        self.assertEqual(api.last_id(record), 0)


if __name__ == "__main__":
    unittest.main()
