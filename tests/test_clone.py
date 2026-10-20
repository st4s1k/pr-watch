"""tests/clone.py: copies that read back the same, change apart, and fall back to a plain copy."""
import os
import shutil
import tempfile
import unittest
from unittest import mock

import clone


class CloneTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(dir=os.environ.get("TMPDIR"))
        self.addCleanup(shutil.rmtree, self.dir, True)
        self.source = os.path.join(self.dir, "a.txt")
        with open(self.source, "w") as out:
            out.write("one")

    def read(self, path):
        with open(path) as source:
            return source.read()

    def test_a_cloned_file_reads_back_the_same_and_writing_it_leaves_the_source(self):
        target = os.path.join(self.dir, "b.txt")
        clone.file(self.source, target)
        self.assertEqual(self.read(target), "one")
        with open(target, "w") as out:
            out.write("two")
        self.assertEqual(self.read(self.source), "one")

    def test_a_failed_clone_falls_back_to_a_plain_copy(self):
        target = os.path.join(self.dir, "b.txt")
        with mock.patch.object(clone.subprocess, "run", return_value=mock.Mock(returncode=1)):
            clone.file(self.source, target)
        self.assertEqual(self.read(target), "one")

    def test_a_cloned_tree_keeps_its_links_and_files(self):
        os.makedirs(os.path.join(self.dir, "t", "sub"))
        shutil.copy(self.source, os.path.join(self.dir, "t", "sub", "a.txt"))
        os.symlink("sub/a.txt", os.path.join(self.dir, "t", "link"))
        target = os.path.join(self.dir, "u")
        clone.tree(os.path.join(self.dir, "t"), target)
        self.assertEqual(self.read(os.path.join(target, "sub", "a.txt")), "one")
        self.assertEqual(os.readlink(os.path.join(target, "link")), "sub/a.txt")

    def test_a_tree_with_ignored_names_leaves_them_out_and_a_failed_clone_still_copies(self):
        os.makedirs(os.path.join(self.dir, "t", "__pycache__"))
        shutil.copy(self.source, os.path.join(self.dir, "t", "a.txt"))
        target = os.path.join(self.dir, "u")
        with mock.patch.object(clone.subprocess, "run", return_value=mock.Mock(returncode=1)):
            clone.tree(os.path.join(self.dir, "t"), target, ignore=shutil.ignore_patterns("__pycache__"))
        self.assertEqual(sorted(os.listdir(target)), ["a.txt"])


if __name__ == "__main__":
    unittest.main()
