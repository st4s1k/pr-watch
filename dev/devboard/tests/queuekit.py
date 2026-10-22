"""A made-up clone with a bare origin for the tests of the queue folder (runner/queuedir.py and the parts that use it):
a git repo on main whose dev/ holds work.md and a copy of runner/ (no ts/), pushed to origin; another clone of the same
origin on request. The parts run from the copy with PR_WATCH_REPO on the clone. Nothing real is read or written."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
WORK = "# Tools queue\n\n## Queue (in order)\n\n## Done\n"
IDENTITY = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}


def git(folder, *args):
    done = subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, env={**os.environ, **IDENTITY})
    if done.returncode:
        raise AssertionError(f"git {' '.join(args)}: {done.stderr}")
    return done.stdout.strip()


def item(title, size="S", kind="bug", extra=""):
    return f"**{title}** *({size} · {kind})* Words of {title}.\n{extra}"


class QueueClone(unittest.TestCase):
    work_md = WORK                                    # dev/work.md on main

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = os.path.realpath(tmp.name)
        self.origin = os.path.join(self.tmp, "origin.git")
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", self.origin], check=True)
        self.clone = os.path.join(self.tmp, "clone")
        os.makedirs(os.path.join(self.clone, "dev"))
        git(self.clone, "init", "-q", "-b", "main")
        with open(os.path.join(self.clone, "dev", "work.md"), "w") as f:
            f.write(self.work_md)
        with open(os.path.join(self.clone, "dev", ".gitignore"), "w") as f:
            f.write("state/\n/queue/\ninbox/\n")
        git(self.clone, "add", "-A")
        git(self.clone, "commit", "-q", "-m", "start")
        git(self.clone, "remote", "add", "origin", self.origin)
        git(self.clone, "push", "-q", "-u", "origin", "main")
        self.tools = os.path.join(self.clone, "dev")
        self.copy_runner(self.tools)

    def copy_runner(self, tools):
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(tools, "runner"),
                        ignore=shutil.ignore_patterns("ts", "__pycache__"))
        os.makedirs(os.path.join(tools, "state"), exist_ok=True)
        open(os.path.join(tools, "state", "queue.log"), "w").close()

    def second_clone(self):
        """Another Mac: a clone of the same origin with its own runner copy; its dev/ folder."""
        other = os.path.join(self.tmp, "other")
        subprocess.run(["git", "clone", "-q", self.origin, other], check=True, capture_output=True)
        self.copy_runner(os.path.join(other, "dev"))
        return os.path.join(other, "dev")

    def run_part(self, name, *args, tools=None):
        tools = tools or self.tools
        env = {**os.environ, **IDENTITY, "PR_WATCH_REPO": os.path.dirname(tools)}
        return subprocess.run([sys.executable, os.path.join(tools, "runner", name), *args], capture_output=True, text=True,
                              env=env)

    def read(self, *path):
        with open(os.path.join(*path)) as f:
            return f.read()

    def write(self, name, text):
        path = os.path.join(self.tmp, name)
        with open(path, "w") as f:
            f.write(text)
        return path

    def folder(self, lane="tools", tools=None):
        return sorted(os.listdir(os.path.join(tools or self.tools, "queue", lane))) if os.path.isdir(
            os.path.join(tools or self.tools, "queue", lane)) else []

    def on_origin(self, lane="tools"):
        """The item files of origin's `queue` branch for <lane>."""
        shown = subprocess.run(["git", "-C", self.origin, "ls-tree", "--name-only", f"queue:{lane}/"], capture_output=True,
                               text=True)
        return sorted(shown.stdout.split())
