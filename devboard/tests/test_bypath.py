"""Scripts run by their path: each tracked file that starts with a #! line is executable in git (100755), and each
script the runners' texts name by its full path (runner/prompt.md, runner/prompt-tools.md, lookcheck.py's message)
starts with one, so a build session's shell runs it as written. On 2026-10-08 a bug build ran
`~/Workspace/pr-watch-tools/runner/ship.py …` as the prompt says and got "permission denied": ship.py was 100644
since its first commit.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import re
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
RUNNER = os.path.join(ROOT, "runner")
BY_PATH = re.compile(r"~/Workspace/pr-watch-tools/([\w./-]+?\.(?:py|sh))\b")  # a script named by its full path


def modes():
    """Each tracked file's mode in git's index: 100755 or 100644 (120000 a link, 160000 a submodule)."""
    listing = subprocess.run(["git", "-C", ROOT, "ls-files", "-s"], capture_output=True, text=True).stdout
    return {line.split("\t", 1)[1]: line.split(" ")[0] for line in listing.splitlines()}


def starts_with_hash_bang(path):
    with open(os.path.join(ROOT, path), "rb") as source:
        return source.read(2) == b"#!"


def scripts():
    """Each script named by its full path in runner/'s texts, with the file that names it."""
    found = {}
    for name in sorted(os.listdir(RUNNER)):
        if name.endswith((".md", ".py")):
            with open(os.path.join(RUNNER, name)) as source:
                for path in BY_PATH.findall(source.read()):
                    found.setdefault(path, "runner/" + name)
    return found


class ByPath(unittest.TestCase):
    def test_ship_py_is_executable_in_git(self):
        self.assertEqual(modes().get("runner/ship.py"), "100755")

    def test_the_build_prompt_runs_ship_py_by_its_path(self):
        self.assertIn("runner/ship.py", scripts())

    def test_every_script_named_by_its_path_is_tracked_and_starts_with_a_hash_bang(self):
        tracked = modes()
        for path, named_in in scripts().items():
            with self.subTest(path=path, named_in=named_in):
                self.assertIn(path, tracked, f"{named_in} runs {path}, which git does not track")
                self.assertTrue(starts_with_hash_bang(path), f"{named_in} runs {path} by its path; it has no #! line")

    def test_every_file_with_a_hash_bang_is_executable_in_git(self):
        plain = [path for path, mode in modes().items()
                 if mode == "100644" and os.path.isfile(os.path.join(ROOT, path)) and starts_with_hash_bang(path)]
        self.assertEqual(plain, [], "these start with #! but are 100644 in git: git update-index --chmod=+x them")


if __name__ == "__main__":
    unittest.main()
