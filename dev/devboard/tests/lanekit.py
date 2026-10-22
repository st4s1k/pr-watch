"""A made-up clone for the tests of the runner's Python parts that queue items (queue-add.py, tests-move.py): a git repo
with WORK.md and dev/tests-work.md, a work folder with a clone of it as the tests runner's build folder, and a copy of
runner/ (no ts/) as its dev/runner, with an empty state/queue.log. Nothing real is read or written: the parts run from
the copy with PR_WATCH_REPO and PR_WATCH_WORK on the temp folders."""
import glob
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
TESTS_WORK = "# Tests\n\n## Queue (in order)\n\n"
WORK = "## Queue (in order)\n\n## Bugs (in order)\n\n"


def git(folder, *args):
    subprocess.run(["git", "-C", folder, "-c", "user.name=t", "-c", "user.email=t@t", *args], check=True,
                   capture_output=True)


class MadeUpClone(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = tmp.name
        self.clone = os.path.join(tmp.name, "clone")
        self.tools = os.path.join(self.clone, "dev")
        os.makedirs(self.tools)
        git(self.clone, "init", "-q")
        with open(os.path.join(self.tools, "tests-work.md"), "w") as f:
            f.write(TESTS_WORK)
        with open(os.path.join(self.clone, "WORK.md"), "w") as f:
            f.write(WORK)
        git(self.clone, "add", "-A")
        git(self.clone, "commit", "-qm", "start")
        self.work = os.path.join(tmp.name, "work")
        os.makedirs(self.work)
        git(self.work, "clone", "-q", self.clone, "dev")
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.tools, "runner"),
                        ignore=shutil.ignore_patterns("ts", "__pycache__"))
        os.makedirs(os.path.join(self.tools, "state"))
        open(os.path.join(self.tools, "state", "queue.log"), "w").close()

    def run_part(self, name, *args):
        env = {**os.environ, "PR_WATCH_REPO": self.clone, "PR_WATCH_WORK": self.work}
        return subprocess.run([sys.executable, os.path.join(self.tools, "runner", name), *args], capture_output=True,
                              text=True, env=env)

    def files(self, *inbox, ext="item"):
        return sorted(os.path.basename(f) for f in glob.glob(os.path.join(self.tools, "inbox", *inbox, f"*.{ext}")))

    def read_all(self, folder, names):
        """The text of those inbox files, together."""
        out = []
        for name in names:
            with open(os.path.join(self.tools, "inbox", folder, name)) as f:
                out.append(f.read())
        return "".join(out)
