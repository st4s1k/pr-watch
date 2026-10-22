"""queue-add.py --lane tests: a failing test's item goes to the tests runner's queue (inbox/tests/, its list in
dev/tests-work.md) and nowhere else, at the place that list gives it, and said as "tests place N of M" (the
maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and put them in a separate
runner"). Run from a copy of the runner folder in a made-up clone (lanekit.py): nothing real is read or written.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import unittest

from lanekit import MadeUpClone, git

ITEM = "**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n"
OTHER = "**tests.test_b.B.test_two fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n"


class Lane(MadeUpClone):
    def add(self, name, text, *flags):
        src = os.path.join(self.tmp, "item.txt")
        with open(src, "w") as f:
            f.write(text)
        return self.run_part("queue-add.py", name, src, *flags)

    def test_the_item_goes_to_inbox_tests_alone_and_says_tests_place(self):
        ran = self.add("bug-a", ITEM, "--lane", "tests")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("tests place 1 of 1", ran.stdout)
        self.assertEqual(self.files("tests"), ["01-bug-a.item"])
        self.assertEqual(self.files("bugs") + self.files(), [])

    def test_the_second_item_counts_the_first_waiting_in_the_inbox(self):
        self.add("bug-a", ITEM, "--lane", "tests")
        ran = self.add("bug-b", OTHER, "--force", "--lane", "tests")
        self.assertIn("tests place 2 of 2", ran.stdout)
        self.assertEqual(self.files("tests"), ["01-bug-a.item", "02-bug-b.item"])

    def test_with_no_lane_a_bug_goes_to_inbox_bugs_as_before(self):
        ran = self.add("bug-a", ITEM)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual((self.files("bugs"), self.files("tests")), (["01-bug-a.item"], []))

    def test_a_queue_with_no_tests_file_is_empty(self):
        git(self.clone, "rm", "-q", "dev/tests-work.md")
        git(self.clone, "commit", "-qm", "gone")
        git(os.path.join(self.work, "dev"), "pull", "-q")
        ran = self.add("bug-a", ITEM, "--lane", "tests")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("tests place 1 of 1", ran.stdout)


if __name__ == "__main__":
    unittest.main()
