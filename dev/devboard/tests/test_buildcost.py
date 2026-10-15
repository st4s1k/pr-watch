"""usage/buildcost.py: a build's own time and cost, its transcript and its agents'; a build that follows plan sessions or
took over from failed builds counts them too, the sessions its .how names on the 4th and 5th lines (runner/ts/session.ts;
specs/plan-build-split.md). A temp HOME with made-up transcripts: nothing real is read.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def reply(n, output):
    return json.dumps({"timestamp": "2026-10-15T09:%02d:00Z" % n, "requestId": "r%d" % n,
                       "message": {"id": "m%d" % n, "model": "claude-opus-5-5", "usage": {"output_tokens": output}}}) + "\n"


class BuildCost(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.home, True)
        self.repo = os.path.join(self.home, "pr-watch")
        self.tools = os.path.join(self.repo, "dev")
        for folder in ("usage", "runner"):
            shutil.copytree(os.path.join(TOOLS, folder), os.path.join(self.tools, folder),
                            ignore=shutil.ignore_patterns("__pycache__", "*.json", "ts", "fonts"))
        self.project = os.path.join(self.home, ".claude", "projects", re.sub(r"[^A-Za-z0-9]", "-", self.repo))
        for sid, output in (("p1", 1000000), ("f1", 2000000), ("b1", 4000000)):       # a plan, a failed build, the retry
            write(os.path.join(self.project, sid + ".jsonl"), reply(1, output))
        sessions = os.path.join(self.tools, "sessions")
        for name, sid in (("20261015-090000-plan", "p1"), ("20261015-091000-build", "f1"), ("20261015-092000-build", "b1")):
            write(os.path.join(sessions, name + ".txt"), "READY abc item\n")
            write(os.path.join(sessions, name + ".txt.sid"), sid + "\n")

    def costs(self, how):
        write(os.path.join(self.tools, "sessions", "20261015-092000-build.txt.how"), how)
        env = dict(os.environ, HOME=self.home)
        out = subprocess.run([sys.executable, os.path.join(self.tools, "usage", "buildcost.py"), "20261015-0920"],
                             capture_output=True, text=True, env=env, cwd=self.tools).stdout
        return [float(x) for x in re.findall(r"main +([\d.]+) M", out)]

    def test_the_plan_and_the_failed_build_named_in_the_how_count_in_the_builds_cost(self):
        alone = self.costs("build · opus · high · workflows off\nrunner\nqueue\n")
        self.assertEqual(len(alone), 1)
        named = self.costs("retry · opus · high · workflows off\nrunner\nqueue\n20261015-090000-plan.txt\n20261015-091000-build.txt\n")
        self.assertAlmostEqual(named[0], alone[0] * 7 / 4, places=1)                  # 4 + 1 + 2 million tokens' units
        plan_only = self.costs("build · opus · high · workflows off\nrunner\nqueue\n20261015-090000-plan.txt\n\n")
        self.assertAlmostEqual(plan_only[0], alone[0] * 5 / 4, places=1)
        gone = self.costs("build · opus · high · workflows off\nrunner\nqueue\n20261015-000000-plan.txt ../x\n")
        self.assertEqual(gone, alone)                                                 # a session gone, or no name: nothing


if __name__ == "__main__":
    unittest.main()
