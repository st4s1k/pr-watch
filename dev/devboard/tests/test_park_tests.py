"""park.py on an item of the tests runner's queue (dev/tests-work.md beside WORK.md in the park folder): it leaves that
file, its text is kept in the parked folder, and the entry goes under WORK.md's "Waiting for the maintainer"; an item
in WORK.md is parked as before. Run in a temp folder.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PARK = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "park.py")
WORK = "## Queue (in order)\n\n1. **A feature.** *(S · feature)* Stays.\n\n## Waiting for the maintainer\n\nNothing.\n\n## Later\n"
TESTS = ("# Tests\n\n## Queue (in order)\n\n1. **tests.a.A.test_x fails on v1.** *(S · bug)* One.\n"
         "2. **tests.b.B.test_y fails on v1.** *(S · bug)* Two.\n\n")


class ParkTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = tmp.name
        os.makedirs(os.path.join(self.dir, "dev"))
        for name, text in (("WORK.md", WORK), ("dev/tests-work.md", TESTS)):
            with open(os.path.join(self.dir, name), "w") as f:
                f.write(text)

    def park(self, subject, *more):
        return subprocess.run([sys.executable, PARK, os.path.join(self.dir, "WORK.md"), subject, "it fails", "abc1234",
                               os.path.join(self.dir, "dev", "parked"), *more], capture_output=True, text=True)

    def read(self, name):
        with open(os.path.join(self.dir, name)) as f:
            return f.read()

    def test_a_tests_item_leaves_its_file_and_waits_in_work_md(self):
        ran = self.park("tests.a.A.test_x fails on v1.")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(ran.stdout.split("\t")[0], "tests.a.A.test_x fails on v1.")
        self.assertNotIn("test_x", self.read("dev/tests-work.md"))
        self.assertIn("test_y", self.read("dev/tests-work.md"))
        self.assertIn("- **tests.a.A.test_x fails on v1.** Parked by the queue runner", self.read("WORK.md"))
        self.assertIn("A feature.", self.read("WORK.md"))                       # the Queue stays
        self.assertIn("inbox/tests/", self.read("WORK.md"))                    # put back where it came from
        self.assertTrue(os.path.exists(os.path.join(self.dir, "dev", "parked", "tests-a-a-test-x-fails-on-v1.item")))

    def test_a_work_md_item_is_parked_as_before_and_the_tests_file_stays(self):
        ran = self.park("A feature.")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(self.read("dev/tests-work.md"), TESTS)
        self.assertNotIn("1. **A feature.**", self.read("WORK.md"))

    def test_a_copy_left_in_the_bugs_stays_there_the_tests_file_is_looked_in_first(self):
        with open(os.path.join(self.dir, "WORK.md"), "w") as f:
            f.write(WORK.replace("## Waiting", "## Bugs (in order)\n\n1. **tests.a.A.test_x fails on v1.** *(S · bug)* Old copy.\n\n## Waiting"))
        ran = self.park("tests.a.A.test_x fails on v1.")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertNotIn("test_x", self.read("dev/tests-work.md"))
        self.assertIn("1. **tests.a.A.test_x fails on v1.** *(S · bug)* Old copy.", self.read("WORK.md"))   # the Bugs copy: its removal's

    def test_an_item_in_neither_fails_and_with_anyway_waits_with_nothing_leaving(self):
        self.assertEqual(self.park("Gone.").returncode, 1)
        self.assertEqual(self.park("Gone.", "--anyway").returncode, 0)
        self.assertEqual(self.read("dev/tests-work.md"), TESTS)
        self.assertIn("**Gone.**", self.read("WORK.md"))


if __name__ == "__main__":
    unittest.main()
