"""Where the tools find the clone and its work folders: from where the tools are, never from one Mac's folders (the
maintainer, 2026-10-13: "I want to be able to continue development from any github host or machine"). The tools root
is the clone's dev/, the clone its parent, and every work folder work(<name>), together in pr-watch-work beside the
clone ("yes group them"), unless PR_WATCH_WORK names another place. runner/paths.py (the Python parts) and
runner/ts/world.mjs's folders() (the runner in node) say the same. A copy of the tools in a temp clone, run for real.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_paths.py'
"""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
TAKEN = ("PR_WATCH_REPO", "PR_WATCH_WORK", "LANE")


class Folders(unittest.TestCase):
    def setUp(self):
        self.top = os.path.realpath(tempfile.mkdtemp())
        self.clone = os.path.join(self.top, "src", "prw")                        # any name, anywhere
        self.t = os.path.join(self.clone, "dev")
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.t, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(TOOLS, "devboard", "hooks"), os.path.join(self.t, "devboard", "hooks"))
        self.env = {k: v for k, v in os.environ.items() if k not in TAKEN}

    def tearDown(self):
        shutil.rmtree(self.top)

    def python(self, **env):
        code = ("import json, paths; print(json.dumps({'root': paths.ROOT, 'repo': paths.REPO, 'work': paths.WORK, "
                "'dev': paths.work('dev'), 'project': paths.claude_project()}))")
        ran = subprocess.run(["/usr/bin/python3", "-c", code], cwd=os.path.join(self.t, "runner"), capture_output=True,
                             text=True, env=dict(self.env, **env), timeout=60)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return json.loads(ran.stdout)

    def node(self, **env):
        code = ("import { folders } from './world.mjs'; const f = folders(); console.log(JSON.stringify({ t: f.t, "
                "repo: f.repo, w: f.w, dev: f.dev, fix: f.fix, test: f.test, ship: f.work('ship') }))")
        ran = subprocess.run(["/bin/bash", "-c", 'T="$1"; . "$T/runner/ts.sh"; cd "$T/runner/ts" && "$(find_node)" '
                              '--no-warnings --input-type=module -e "$2"', "node", self.t, code],
                             capture_output=True, text=True, env=dict(self.env, **env), timeout=60)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return json.loads(ran.stdout)

    def test_the_clone_is_the_tools_parent_and_the_work_folders_sit_together_beside_it(self):
        work = os.path.join(self.top, "src", "pr-watch-work")
        project = os.path.expanduser("~/.claude/projects/") + re.sub(r"[^A-Za-z0-9]", "-", self.clone)   # Claude Code's
        self.assertEqual(self.python(), {"root": self.t, "repo": self.clone, "work": work, "dev": os.path.join(work, "dev"),
                                         "project": project})
        self.assertEqual(self.node(), {"t": self.t, "repo": self.clone, "w": work, "dev": os.path.join(work, "dev"),
                                       "fix": os.path.join(work, "fix"), "test": os.path.join(work, "test"),
                                       "ship": os.path.join(work, "ship")})

    def test_the_bug_runner_has_its_own_folders(self):
        work = os.path.join(self.top, "src", "pr-watch-work")
        f = self.node(LANE="bugs")
        self.assertEqual((f["dev"], f["fix"]), (os.path.join(work, "bugs"), os.path.join(work, "bugfix")))

    def test_pr_watch_work_names_another_place_for_them(self):
        other = os.path.join(self.top, "elsewhere")
        self.assertEqual(self.python(PR_WATCH_WORK=other)["dev"], os.path.join(other, "dev"))
        self.assertEqual(self.node(PR_WATCH_WORK=other)["ship"], os.path.join(other, "ship"))


if __name__ == "__main__":
    unittest.main()
