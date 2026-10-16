"""The personal and company strings check (tests/strings.sh), as the tools meet it: a pre-commit hook refuses a commit
whose staged file has one and names the file and the line; a clean commit passes; the tools' check (check.sh strings)
fails on a tracked one. Found 2026-10-15: nine dev/ files gained such strings and nothing in the tools said so. All in
a temp repo with copies of the script and the hook; the words are put together here, so this file has none.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_strings.py'
"""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
REPO = os.path.dirname(TOOLS)
USER_ID = "5" + "01"                                   # the user id, as a number of its own
HOST_NAME = "Stan" + "islav"                          # a name from a note


def git(folder, *args, check=True):
    return subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, check=check)


class Strings(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="strings-")
        self.addCleanup(shutil.rmtree, self.dir)
        os.makedirs(os.path.join(self.dir, "tests"))
        os.makedirs(os.path.join(self.dir, "dev", "git-hooks"))
        os.makedirs(os.path.join(self.dir, "dev", "notes"))
        shutil.copy(os.path.join(REPO, "tests", "strings.sh"), os.path.join(self.dir, "tests"))
        shutil.copy(os.path.join(TOOLS, "git-hooks", "pre-commit"), os.path.join(self.dir, "dev", "git-hooks"))
        git(self.dir, "init", "-q")
        git(self.dir, "config", "user.email", "a@b.c")
        git(self.dir, "config", "user.name", "x")
        git(self.dir, "config", "core.hooksPath", "dev/git-hooks")
        git(self.dir, "add", "-A")
        git(self.dir, "commit", "-q", "-m", "start", "--no-verify")

    def write(self, path, text):
        with open(os.path.join(self.dir, path), "w") as out:
            out.write(text)

    def commit(self, path, text):
        self.write(path, text)
        git(self.dir, "add", path)
        return git(self.dir, "commit", "-q", "-m", "change", check=False)

    def test_a_clean_commit_passes(self):
        self.assertEqual(self.commit("dev/notes/a.md", "nothing here\n").returncode, 0)

    def test_a_note_with_a_name_is_refused_naming_file_and_line(self):
        done = self.commit("dev/notes/a.md", "fine\nasked " + HOST_NAME + " today\n")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("dev/notes/a.md:2:", done.stdout + done.stderr)
        self.assertEqual(git(self.dir, "log", "--oneline").stdout.count("\n"), 1)

    def test_the_user_id_as_a_number_of_its_own_is_refused_inside_a_longer_one_it_passes(self):
        self.assertNotEqual(self.commit("dev/a.py", "PID = " + USER_ID + "\n").returncode, 0)
        git(self.dir, "reset", "-q", "--hard")
        self.assertEqual(self.commit("dev/b.py", "N = 1" + USER_ID + "2\n").returncode, 0)

    def test_the_tools_check_fails_on_a_tracked_one(self):
        self.write("dev/a.py", "PID = " + USER_ID + "\n")
        git(self.dir, "add", "dev/a.py")
        script = os.path.join(TOOLS, "devboard", "check.sh")
        done = subprocess.run([script, "--no-update", "strings"], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stdout)       # the real repo is clean
        run = subprocess.run([os.path.join(self.dir, "tests", "strings.sh")], capture_output=True, text=True)
        self.assertEqual(run.returncode, 1)
        self.assertIn("dev/a.py:1:", run.stdout)


if __name__ == "__main__":
    unittest.main()
