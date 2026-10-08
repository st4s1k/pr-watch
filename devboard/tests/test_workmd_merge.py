"""workmd-merge.py (runner/workmd-merge.py, runner/nextline.py): when the two runners' ships meet, each changed WORK.md's
"## In progress", the feature runner its "Next:" line, the bug runner its "Next bug:" line. The merge keeps both new
lines, with no clash. Both sides changing the same line or the rest of the section still goes to git merge-file.
Everything runs in a temp folder, the three versions of WORK.md as git hands them to the driver.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
MERGE = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "workmd-merge.py")


def work(feature="Next: A feature.", bug="Next bug: A bug.", note="**Live install state:** on."):
    return f"# Work\n\n## In progress\n\n{feature}\n{bug}\n\n{note}\n\n## Bugs (in order)\n\n1. **A bug.**\n"


class WorkMerge(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="workmd-")
        self.addCleanup(shutil.rmtree, self.home)

    def merge(self, base, ours, theirs):
        """The driver's exit code and what it left in ours (%A)."""
        paths = []
        for name, text in (("base", base), ("ours", ours), ("theirs", theirs)):
            paths.append(os.path.join(self.home, name))
            with open(paths[-1], "w") as out:
                out.write(text)
        code = subprocess.run([MERGE, *paths], capture_output=True).returncode
        with open(paths[1]) as merged:
            return code, merged.read()

    def test_the_two_runners_ships_keep_both_new_lines(self):
        code, merged = self.merge(work(), work(feature="Next: B feature."), work(bug="Next bug: B bug."))
        self.assertEqual((code, merged), (0, work(feature="Next: B feature.", bug="Next bug: B bug.")))

    def test_a_line_one_side_adds_comes_in_its_place(self):
        code, merged = self.merge(work(bug=""), work(feature="Next: B feature.", bug=""), work(bug="Next bug: B bug."))
        self.assertEqual((code, merged), (0, work(feature="Next: B feature.", bug="Next bug: B bug.")))

    def test_the_rest_changed_by_one_side_comes_too(self):
        code, merged = self.merge(work(), work(feature="Next: B feature."), work(bug="Next bug: B bug.", note="Off."))
        self.assertEqual((code, merged), (0, work(feature="Next: B feature.", bug="Next bug: B bug.", note="Off.")))

    def test_both_changing_the_same_line_still_clashes(self):
        code, merged = self.merge(work(), work(feature="Next: B feature."), work(feature="Next: C feature."))
        self.assertEqual(code, 1)
        self.assertIn("<<<<<<<", merged)

    def test_both_changing_the_rest_still_clashes(self):
        code, merged = self.merge(work(), work(feature="Next: B feature.", note="Off."), work(note="Paused."))
        self.assertEqual(code, 1)
        self.assertIn("<<<<<<<", merged)

    def test_a_line_one_side_drops_stays_dropped(self):
        code, merged = self.merge(work(), work(feature="Next: B feature."), work(bug=""))
        self.assertEqual((code, merged), (0, work(feature="Next: B feature.", bug="")))


if __name__ == "__main__":
    unittest.main()
