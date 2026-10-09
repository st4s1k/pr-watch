"""A carried finding's line follows main's changes (bin/rebase/linemap.py): lines added or removed above it move it; a
line main changed or removed goes to the start of that change. git in a folder of the test's own; no install.
Seconds."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from rebase import api  # noqa: E402

ALONE = {"GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",   # git without this Mac's own settings
         "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}


class LineMap(unittest.TestCase):

    def test_insertions_deletions_and_changes(self):
        where = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, where, True)
        patched = mock.patch.dict(os.environ, ALONE)
        patched.start()
        self.addCleanup(patched.stop)

        def git(*args):
            done = subprocess.run(["git", "-C", where, *args], check=True, capture_output=True, text=True)
            return done.stdout.strip()

        def commit(lines):
            with open(os.path.join(where, "f.txt"), "w") as out:
                out.write("".join(f"{line}\n" for line in lines))
            git("add", "-A")
            git("commit", "-q", "-m", "x")
            return git("rev-parse", "HEAD")
        git("init", "-q", "-b", "main")
        old = commit(range(1, 11))
        new = commit(["0", 1, 2, 4, 5, "six", 7, 8, 9, 10])   # 0 added, 3 removed, 6 changed
        self.assertEqual([api.line_map(where, old, new, "f.txt", line) for line in (1, 2, 3, 4, 6, 7, 10)],
                         [2, 3, 3, 4, 6, 7, 10])
        self.assertEqual(api.line_map(where, old, "f" * 40, "f.txt", 7), 7, "git cannot tell: the line stays")


if __name__ == "__main__":
    unittest.main()
