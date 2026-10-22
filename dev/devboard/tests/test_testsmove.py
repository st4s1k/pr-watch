"""tests-move.py: the tests job's items already in WORK.md's Bugs ("<test> fails on vX", "Found by the tests job"; a
flaky test's "<test> passes every time." with "Flaky:") move to the tests runner's queue once, by remove + add (the
maintainer, 2026-10-21: "take the tests from the bug runner queue and put them in a separate runner"): each added to
inbox/tests/ with its text and its Queued line as they were, a removal of it in inbox/bugs/; a real bug stays.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import unittest

from lanekit import MadeUpClone

FAILS = ("%d. **tests.test_a.A.test_%s fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3. "
         "Alone: `tests/run.sh tests.test_a.A.test_%s`.\n   Queued: 2026-10-20 09:15\n")
FLAKY = ("%d. **test_f passes every time.** *(S · bug)* Flaky: it failed in the run of abc1234 and passed in the "
         "rerun.\n   Queued: 2026-10-20 10:00\n")
REAL = "%d. **The panel loses its place.** *(S · bug)* A real bug, Found by a person.\n   Queued: 2026-10-19 08:00\n"


class Move(MadeUpClone):
    def setUp(self):
        super().setUp()
        self.work_md = os.path.join(self.tmp, "WORK.md")
        with open(self.work_md, "w") as f:
            f.write("## Queue (in order)\n\n## Bugs (in order)\n\n" + FAILS % (1, "one", "one") + REAL % 2 +
                    FAILS % (3, "two", "two") + FLAKY % 4 + "\n## Waiting for the maintainer\n\nNothing.\n")

    def test_the_tests_items_are_added_to_the_tests_queue_and_removed_from_bugs_and_the_real_bug_stays(self):
        ran = self.run_part("tests-move.py", self.work_md)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(ran.stdout.strip().splitlines()[-1], "moved 3 test items from Bugs")
        self.assertEqual(len(self.files("tests")), 3)
        self.assertEqual(self.files("bugs"), [])
        removals = self.files("bugs", ext="txt")
        self.assertEqual(len(removals), 3)
        self.assertEqual(self.files(), [])
        text = self.read_all("tests", self.files("tests"))
        self.assertIn("Queued: 2026-10-20 09:15", text)                       # its Queued line kept
        self.assertIn("**test_f passes every time.**", text)
        self.assertNotIn("The panel loses its place", text)
        said = self.read_all("bugs", removals)
        self.assertNotIn("The panel loses its place", said)
        self.assertIn("tests.test_a.A.test_one fails on v1.2.3", said)

    def test_a_work_md_with_none_moves_nothing(self):
        with open(self.work_md, "w") as f:
            f.write("## Queue (in order)\n\n## Bugs (in order)\n\n" + REAL % 1)
        ran = self.run_part("tests-move.py", self.work_md)
        self.assertEqual(ran.stdout.strip().splitlines()[-1], "moved 0 test items from Bugs")
        self.assertEqual(self.files("tests") + self.files("bugs", ext="txt"), [])


if __name__ == "__main__":
    unittest.main()
