"""The runners' session settings: runner/settings.py reads what the dev board wrote (state/sessions.json), each part
checked, the defaults otherwise (a plan line and a build line a runner, "by size" resolved to medium for an S item and
high for a larger one; a file from before the split read in the new shape); a runner's session (runner/ts/session.ts, the part alone through node) starts claude
with that lane's --model and --effort, adds the workflows note to a build's prompt when they are on, writes what it
runs on beside its answer (<answer>.how) and says it in its queue.log line. A made-up claude on PATH, a temp HOME:
nothing real runs.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

import cleanup

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "runner"))
import settings as S  # noqa: E402
from test_toolsrunner import after_charter, task  # noqa: E402

CLAUDE = """#!/bin/bash
printf '%s\\n' "$@" > "$ARGS"
pwd > "$ARGS.cwd"
echo "{\\"type\\":\\"result\\",\\"result\\":\\"${ANSWER:-READY abc1234 build}\\"}"
"""


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


class Line(unittest.TestCase):
    def test_the_stage_and_the_size_pick_the_line_and_default_effort_is_said_only_to_a_caller_that_passes_none(self):
        with tempfile.TemporaryDirectory() as d:                    # a copy: never the live state/sessions.json
            os.makedirs(os.path.join(d, "runner"))
            for name in ("settings.py", "paths.py"):
                shutil.copy(os.path.join(TOOLS, "runner", name), os.path.join(d, "runner", name))
            run = lambda *a: subprocess.run([sys.executable, os.path.join(d, "runner", "settings.py"), *a],
                                            capture_output=True, text=True).stdout
            self.assertEqual(run("", "--says-default"), "sonnet high off\n")             # nothing written: build, size unknown
            self.assertEqual(run("", "--stage", "plan"), "opus high off\n")
            self.assertEqual(run("bugs", "--stage", "build", "--size", "S"), "sonnet medium off\n")
            self.assertEqual(run("bugs", "--stage", "plan", "--size", "S"), "opus medium off\n")
            self.assertEqual(run("", "--stage", "build", "--size", "XL"), "sonnet high off\n")
            with open(os.path.join(d, "state", "sessions.json"), "w") as f:      # paths.py made state/ in the copy
                json.dump({"tools": {"plan": {"model": "opus", "effort": "xhigh"},
                                     "build": {"model": "default", "effort": "by-size"}, "workflows": True}}, f)
            self.assertEqual(run("tools", "--stage", "plan", "--size", "S"), "opus xhigh on\n")   # a set effort stays
            self.assertEqual(run("tools", "--stage", "build", "--size", "M", "--says-default"), "default high on\n")
            self.assertEqual(run("", "--stage", "build"), "sonnet high off\n")           # another lane: its own
            with open(os.path.join(d, "state", "sessions.json"), "w") as f:
                json.dump({"": {"build": {"model": "x", "effort": "default"}}}, f)
            self.assertEqual(run("", "--says-default"), "x default off\n")
            self.assertEqual(run(""), "x xhigh off\n")            # a loop from before: claude takes no --effort default
            with open(os.path.join(d, "state", "sessions.json"), "w") as f:      # a lane from before the split
                json.dump({"tools": {"model": "opus", "effort": "low", "workflows": True},
                           "bugs": {"model": "default", "effort": "max"}}, f)
            self.assertEqual(run("tools", "--stage", "build", "--size", "S"), "opus medium on\n")   # its model, effort by size
            self.assertEqual(run("tools", "--stage", "plan"), "opus high on\n")
            self.assertEqual(run("bugs", "--stage", "build"), "sonnet high off\n")      # "default" there: Sonnet

    def test_the_cloud_setting_is_each_runners_own_and_off_unless_set_on(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "sessions.json")
            self.assertFalse(S.read(path)["tools"]["cloud"])                  # nothing written: off
            write(path, json.dumps({"tools": {"build": {"model": "sonnet", "effort": "high"}, "cloud": True},
                                    "bugs": {"cloud": "yes"}, "": {"model": "opus", "cloud": True}}))
            got = S.read(path)
            self.assertEqual([got[lane]["cloud"] for lane in ("", "bugs", "tools")], [True, False, True])
        with tempfile.TemporaryDirectory() as d:                    # the runner's way: --cloud prints on or off alone
            os.makedirs(os.path.join(d, "runner"))
            for name in ("settings.py", "paths.py"):
                shutil.copy(os.path.join(TOOLS, "runner", name), os.path.join(d, "runner", name))
            run = lambda *a: subprocess.run([sys.executable, os.path.join(d, "runner", "settings.py"), *a],
                                            capture_output=True, text=True)
            self.assertEqual((run("tools", "--cloud").stdout, run("tools", "--cloud").returncode), ("off\n", 0))
            write(os.path.join(d, "state", "sessions.json"), json.dumps({"tools": {"cloud": True}}))
            self.assertEqual(run("tools", "--cloud").stdout, "on\n")
            self.assertEqual(run("bugs", "--cloud").stdout, "off\n")              # another lane: its own

    def test_the_tests_runners_load_limit_is_20_by_default_the_saved_number_when_set_and_20_for_junk(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "runner"))
            for name in ("settings.py", "paths.py"):
                shutil.copy(os.path.join(TOOLS, "runner", name), os.path.join(d, "runner", name))
            run = lambda *a: subprocess.run([sys.executable, os.path.join(d, "runner", "settings.py"), *a],
                                            capture_output=True, text=True).stdout
            self.assertEqual(run("testfix", "--load"), "20\n")                          # nothing written
            for saved, shown in ((31, "31\n"), (0, "20\n"), (500, "20\n"), ("high", "20\n"), (True, "20\n")):
                write(os.path.join(d, "state", "sessions.json"), json.dumps({"testfix": {"load": saved}}))
                self.assertEqual(run("testfix", "--load"), shown, saved)
            self.assertEqual(run("testfix", "--stage", "build", "--size", "S"), "sonnet medium off\n")   # its own lane


class Read(unittest.TestCase):
    def test_what_the_board_wrote_each_part_checked_the_defaults_otherwise(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "sessions.json")
            self.assertEqual(S.read(path), {"": S.DEFAULT, "bugs": S.DEFAULT, "testfix": S.DEFAULT, "tools": S.DEFAULT})
            write(path, json.dumps({"": {"plan": {"model": "opus[1m]", "effort": "max"},
                                         "build": {"model": "haiku", "effort": "low"}, "workflows": True},
                                    "bugs": {"plan": {"model": "x; rm -rf /", "effort": "huge"},
                                             "build": {"model": 5, "effort": ["high"]}, "workflows": "yes"},
                                    "tools": {"build": {"model": "sonnet", "effort": "high"}}}))
            got = S.read(path)
            self.assertEqual(got[""], {"plan": {"model": "opus[1m]", "effort": "max"},
                                       "build": {"model": "haiku", "effort": "low"}, "workflows": True, "cloud": False})
            self.assertEqual(got["bugs"], S.DEFAULT)                  # each bad part is its stage's default
            self.assertEqual(got["tools"], {"plan": S.DEFAULT["plan"], "build": {"model": "sonnet", "effort": "high"},
                                            "workflows": False, "cloud": False})
            write(path, "not json")
            self.assertEqual(S.read(path)["bugs"], S.DEFAULT)

    def test_a_lane_from_before_the_split_reads_as_a_plan_on_opus_and_a_build_on_its_model(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "sessions.json")
            write(path, json.dumps({"": {"model": "opus", "effort": "max", "workflows": True},
                                    "bugs": {"model": "default", "effort": "low"}, "tools": {"effort": "high"},
                                    "x": {"workflows": True}}))
            got = S.read(path)
            self.assertEqual(got[""], {"plan": {"model": "opus", "effort": "by-size"},
                                       "build": {"model": "opus", "effort": "by-size"}, "workflows": True,
                                       "cloud": False})
            self.assertEqual(got["bugs"]["build"], {"model": "sonnet", "effort": "by-size"})
            self.assertEqual(got["tools"]["build"], {"model": "sonnet", "effort": "by-size"})
            write(path, json.dumps({"": {"model": "x; rm -rf /", "effort": "huge", "workflows": True}}))
            self.assertEqual(S.read(path)[""], {**S.DEFAULT, "workflows": True})
            self.assertEqual(S.resolved("by-size", "S"), "medium")
            self.assertEqual(S.resolved("by-size", "M"), "high")
            self.assertEqual(S.resolved("by-size", ""), "high")
            self.assertEqual(S.resolved("low", "S"), "low")


class Session(unittest.TestCase):
    """One Claude session, the part alone (node runner/ts/cli.mjs session)."""

    def setUp(self):
        self.home = cleanup.temp_folder(self)
        self.tools = os.path.join(self.home, "tools")
        os.makedirs(os.path.join(self.home, "Workspace", "pr-watch"))
        os.makedirs(self.tools)
        shutil.copy(os.path.join(TOOLS, "run-queue.sh"), self.tools)
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.tools, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(TOOLS, "usage"), os.path.join(self.tools, "usage"), ignore=shutil.ignore_patterns("*.json"))
        shutil.copytree(os.path.join(TOOLS, "devboard", "hooks"), os.path.join(self.tools, "devboard", "hooks"))   # what
        # the runner's parts in TypeScript share with the board (runner/ts/: the session itself)
        write(os.path.join(self.tools, "state", "health.json"),
              json.dumps({"green": True, "at": time.strftime("%Y-%m-%dT%H:%M:%S"), "failing": [], "red_since": None}))
        self.bin = os.path.join(self.home, "bin")
        write(os.path.join(self.bin, "claude"), CLAUDE)
        os.chmod(os.path.join(self.bin, "claude"), 0o755)
        self.args = os.path.join(self.home, "args.txt")

    def session(self, settings, label="build", lane="", folder="", **more):
        if settings is not None:
            write(os.path.join(self.tools, "state", "sessions.json"), json.dumps(settings))
        env = dict(os.environ, HOME=self.home, LANE=lane, ARGS=self.args, PATH=self.bin + ":" + os.environ["PATH"], **more)
        folder = folder or os.path.join(self.home, "Workspace", "pr-watch")
        end = os.path.join(self.home, "end")
        r = cleanup.run(self, ["/bin/bash", "-c", 'T="$PWD"; . runner/ts.sh; run_node session "$@"', "part", label, folder,
                               end, "Do the task."], cwd=self.tools, env=env, timeout=60)
        with open(self.args) as f:
            args = f.read().splitlines()
        with open(os.path.join(self.tools, "state", "queue.log")) as f:
            return r, args, f.read().splitlines()[-1]

    def test_the_lanes_model_and_effort_go_to_claude_and_its_line_says_them(self):
        r, args, line = self.session({"": {"plan": {"model": "haiku", "effort": "low"},
                                           "build": {"model": "opus", "effort": "max"}, "workflows": False}})
        self.assertEqual(args[args.index("--model") + 1], "opus")
        self.assertEqual(args[args.index("--effort") + 1], "max")
        self.assertEqual(task(after_charter("\n".join(args[1:args.index("--model")]))), "Do the task.")   # no workflows note
        self.assertRegex(line, r"  build session: READY abc1234 build · .* · opus · max · workflows off$")
        hows = [f for f in os.listdir(os.path.join(self.tools, "sessions")) if f.endswith(".how")]
        with open(os.path.join(self.tools, "sessions", hows[0])) as f:
            self.assertEqual(f.read(), "build · opus · max · workflows off\nrunner\nqueue\n")   # its stage first,
            # then its lane, then its Pause's

    def test_the_default_model_passes_no_model_and_the_bug_runner_reads_its_own(self):
        settings = {"": {"build": {"model": "opus", "effort": "max"}},
                    "bugs": {"build": {"model": "default", "effort": "low"}}}
        _, args, line = self.session(settings, lane="bugs")
        self.assertNotIn("--model", args)
        self.assertEqual(args[args.index("--effort") + 1], "low")
        self.assertTrue(line.endswith("· default · low · workflows off"))
        os.remove(os.path.join(self.tools, "state", "sessions.json"))
        _, args, line = self.session(None)                                # nothing written: the build line's defaults
        self.assertEqual((args[args.index("--model") + 1], args[args.index("--effort") + 1]), ("sonnet", "high"))
        self.assertTrue(line.endswith("· sonnet · high · workflows off"))
        _, args, _ = self.session({"": {"build": {"effort": "default"}}})     # default picked: no --effort
        self.assertNotIn("--effort", args)

    def test_the_tools_runner_reads_its_own_lane_runs_in_its_folder_and_its_parked_answer_is_a_result(self):
        folder = os.path.realpath(tempfile.mkdtemp(dir=self.home))
        settings = {"": {"build": {"model": "opus"}}, "tools": {"build": {"model": "sonnet", "effort": "high"}}}
        r, args, line = self.session(settings, lane="tools", folder=folder, ANSWER="PARKED the look is not settled")
        self.assertEqual((args[args.index("--model") + 1], args[args.index("--effort") + 1]), ("sonnet", "high"))
        with open(self.args + ".cwd") as f:
            self.assertEqual(os.path.realpath(f.read().strip()), folder)                  # its worktree, not ~/Workspace/pr-watch
        self.assertRegex(line, r"  build session: PARKED the look is not settled · .* · sonnet · high · workflows off$")
        hows = [f for f in os.listdir(os.path.join(self.tools, "sessions")) if f.endswith(".how")]
        with open(os.path.join(self.tools, "sessions", hows[0])) as f:
            self.assertEqual(f.read().splitlines()[1], "tools")

    def test_workflows_on_a_build_prompt_allows_one_workflow_for_its_review_and_no_other_session_gets_it(self):
        _, args, line = self.session({"": {"build": {"model": "default", "effort": "default"}, "workflows": True}})
        prompt = "\n".join(args[1:args.index("--permission-mode")])
        self.assertTrue(after_charter(prompt).startswith("Do the task.\n\nNothing on the maintainer's screen "))   # then the
        # screen rule
        self.assertIn(".\n\nWORKFLOWS ON, overrides step 4", prompt)
        self.assertIn("then one more that checks their findings", prompt)
        self.assertTrue(line.endswith("· default · default · workflows on"))
        _, args, _ = self.session({"": {"workflows": True}}, label="fix")
        self.assertNotIn("WORKFLOWS ON", "\n".join(args))


if __name__ == "__main__":
    unittest.main()
