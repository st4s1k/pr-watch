"""A finding of your own PR marked not relevant or left as is was left on purpose: a pass that does not name it again
keeps it, with its mark, and does not count it as fixed (bin/selfreview.py's merge()). Bug: trading PR 190's title
finding, marked not relevant, went into "fixed" each time a pass left it out ("1 fixed" with "fixed": []), dropped off
self-start's list, and came back as new. No sandbox: plain functions, a temporary folder, gh answered here."""
import io
import os
import sys
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
import test_selfrecheck as recheck_tests  # noqa: E402  (the module, not its classes: their tests run there only)

API, OLD, NEW = recheck_tests.API, recheck_tests.OLD, recheck_tests.NEW
OPEN = {"id": "f1", "file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "mark": "",
        "since": "new", "link": "https://x/retry.py#L4"}
TITLE = {"id": "f3", "where": "title", "file": "", "line": None, "problem": "The title names no ticket.",
         "mark": "not relevant", "why": "the team's titles name none", "markBy": "you", "since": "new",
         "link": "https://github.com/acme/api/pull/5"}
LEFT = {"id": "f4", "file": "src/db.py", "line": 9, "problem": "The pool has no upper bound.", "mark": "left as is",
        "since": "new", "link": "https://x/db.py#L9"}


class Merge(unittest.TestCase):

    def merge(self, old, fixed, text_only=False):
        return selfreview.merge(API, 5, old, {"head": NEW, "findings": [], "fixed": fixed}, "2026-10-08T10:00:00Z",
                                text_only)

    def test_one_left_out_keeps_its_mark_and_is_not_fixed(self):
        record = self.merge({"head": OLD, "findings": [OPEN, TITLE, LEFT]}, [])
        self.assertEqual(record["findings"], [dict(TITLE, since="earlier"), dict(LEFT, since="earlier")],
                         "each as it was: its mark, why, who marked it and its link")
        self.assertEqual([item["id"] for item in record["fixed"]], ["f1"], "only the open one counts as fixed")

    def test_one_the_pass_names_in_fixed_is_fixed(self):
        record = self.merge({"head": OLD, "findings": [OPEN, TITLE, LEFT]}, ["f4", {"id": "f3"}])
        self.assertEqual([item["id"] for item in record["findings"]], ["f3"], "a dict in the list names nothing")
        self.assertEqual([item["id"] for item in record["fixed"]], ["f1", "f4"])

    def test_a_list_that_is_not_one_names_nothing(self):
        record = self.merge({"head": OLD, "findings": [TITLE]}, "f3")
        self.assertEqual([item["id"] for item in record["findings"]], ["f3"])
        self.assertEqual(record["fixed"], [])

    def test_done_and_fixed_locally_left_out_are_fixed(self):
        done, local = dict(OPEN, id="f5", mark="done"), dict(OPEN, id="f6", mark="fixed locally")
        record = self.merge({"head": OLD, "findings": [done, local]}, [])
        self.assertEqual((record["findings"], [item["id"] for item in record["fixed"]]), ([], ["f5", "f6"]))

    def test_a_pass_on_the_text_alone_keeps_it_too(self):
        record = self.merge({"head": NEW, "findings": [OPEN, TITLE]}, [], text_only=True)
        self.assertEqual([(item["id"], item["mark"]) for item in record["findings"]],
                         [("f1", ""), ("f3", "not relevant")], "the code's as they are, the title's kept")
        self.assertEqual(record["fixed"], [])

    def test_a_new_finding_never_takes_its_id(self):
        """Left out, its id stays in the record, so a later pass never gives it to a new finding."""
        still = {"file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "earlier": "f1"}
        first = selfreview.merge(API, 5, {"head": OLD, "findings": [OPEN, dict(TITLE, id="f2")]},
                                 {"head": NEW, "findings": [still]}, "")
        later = selfreview.merge(API, 5, first, {"head": NEW, "findings": [
            still, {"file": "a.py", "line": 2, "problem": "Leaks a handle."}]}, "")
        self.assertEqual([(item["id"], item["since"]) for item in later["findings"]],
                         [("f1", "earlier"), ("f3", "new"), ("f2", "earlier")])


class NextPass(recheck_tests.Base):

    def end(self):
        return self.end_pass({"head": NEW, "title": "Retry the upload"}, {
            "head": NEW, "summary": "one line", "fixed": [],
            "findings": [{"file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "earlier": "f1"}]})[0]

    def test_self_end_counts_none_fixed_and_the_next_self_start_lists_it(self):
        self.reviewed(findings=[OPEN, TITLE])
        self.assertIn(": 0 new, 0 fixed since 3b57126", self.end())
        said, _ = self.start(recheck=False)
        self.assertIn("  f3 the PR title not relevant The title names no ticket.\n", said)

    def test_a_pass_on_the_text_alone_lists_it(self):
        self.reviewed(findings=[OPEN, TITLE])
        self.end()
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", side_effect=self.gh), redirect_stdout(out):
            code = selfstart.start_info(self.config, API, 5, text_only=True)
        self.assertEqual(code, 0, out.getvalue())
        self.assertIn("  f3 the PR title not relevant The title names no ticket.\n", out.getvalue())


if __name__ == "__main__":
    unittest.main()
