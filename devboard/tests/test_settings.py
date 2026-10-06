"""The runners' session settings: runner/settings.py reads what the dev board wrote (state/sessions.json), each part
checked, the defaults otherwise; run-queue.sh's session() starts claude with that lane's --model and --effort, adds the
workflows note to a build's prompt when they are on, writes what it runs on beside its answer (<answer>.how) and says
it in its queue.log line. A made-up claude on PATH, a temp HOME: nothing real runs.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(TOOLS, "runner"))
import settings as S  # noqa: E402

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
    def test_default_effort_said_only_to_a_caller_that_passes_no_effort_for_it(self):
        with tempfile.TemporaryDirectory() as d:                    # a copy: never the live state/sessions.json
            os.makedirs(os.path.join(d, "runner"))
            for name in ("settings.py", "paths.py"):
                shutil.copy(os.path.join(TOOLS, "runner", name), os.path.join(d, "runner", name))
            run = lambda *a: subprocess.run([sys.executable, os.path.join(d, "runner", "settings.py"), *a],
                                            capture_output=True, text=True).stdout
            self.assertEqual(run("", "--says-default"), "default default off\n")
            self.assertEqual(run("bugs", "--says-default"), "default default off\n")
            with open(os.path.join(d, "state", "sessions.json"), "w") as f:      # paths.py made state/ in the copy
                json.dump({"tools": {"model": "opus", "effort": "low", "workflows": True}}, f)
            self.assertEqual(run("tools", "--says-default"), "opus low on\n")        # the tools runner's own lane
            self.assertEqual(run("", "--says-default"), "default default off\n")
            self.assertEqual(run(""), "default xhigh off\n")       # a loop from before: claude takes no --effort default


class Read(unittest.TestCase):
    def test_what_the_board_wrote_each_part_checked_the_defaults_otherwise(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "sessions.json")
            self.assertEqual(S.read(path), {"": S.DEFAULT, "bugs": S.DEFAULT, "tools": S.DEFAULT})
            write(path, json.dumps({"": {"model": "opus[1m]", "effort": "max", "workflows": True},
                                    "bugs": {"model": "x; rm -rf /", "effort": "huge", "workflows": "yes"},
                                    "tools": {"model": "sonnet", "effort": "high"}}))
            self.assertEqual(S.read(path), {"": {"model": "opus[1m]", "effort": "max", "workflows": True}, "bugs": S.DEFAULT,
                                            "tools": {"model": "sonnet", "effort": "high", "workflows": False}})
            write(path, "not json")
            self.assertEqual(S.read(path)["bugs"], S.DEFAULT)


class Watch(unittest.TestCase):
    def test_a_running_session_is_found_by_its_pid_and_says_what_it_runs_on(self):
        sys.path.insert(0, os.path.join(TOOLS, "board"))
        import progresslists as P
        with tempfile.TemporaryDirectory() as d:
            saved, P.T = P.T, d
            try:
                write(os.path.join(d, "sessions", "20261007-0100-build.txt.pid"), "4242\n")
                write(os.path.join(d, "sessions", "20261007-0100-build.txt.how"), "opus · max · workflows on\n")
                write(os.path.join(d, "sessions", "20261007-0100-build.txt.live"), "01:00 run    x\n01:01 edit   y\n")
                answer = P.answer_of("4242")
                self.assertEqual((P.how(answer), P.steps(answer)), ("opus · max · workflows on", ["01:00 run    x", "01:01 edit   y"]))
                self.assertEqual((P.answer_of("1"), P.how(None), P.steps(None)), (None, "", []))
            finally:
                P.T = saved


class Session(unittest.TestCase):
    """run-queue.sh's session(), sourced without its commands."""

    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.tools = os.path.join(self.home, "tools")
        os.makedirs(os.path.join(self.home, "Workspace", "pr-watch"))
        os.makedirs(self.tools)
        shutil.copy(os.path.join(TOOLS, "run-queue.sh"), self.tools)
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.tools, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(TOOLS, "usage"), os.path.join(self.tools, "usage"), ignore=shutil.ignore_patterns("*.json"))
        write(os.path.join(self.tools, "state", "health.json"),
              json.dumps({"green": True, "at": time.strftime("%Y-%m-%dT%H:%M:%S"), "failing": [], "red_since": None}))
        self.bin = os.path.join(self.home, "bin")
        write(os.path.join(self.bin, "claude"), CLAUDE)
        os.chmod(os.path.join(self.bin, "claude"), 0o755)
        self.args = os.path.join(self.home, "args.txt")

    def tearDown(self):
        shutil.rmtree(self.home)

    def session(self, settings, label="build", lane="", **more):
        if settings is not None:
            write(os.path.join(self.tools, "state", "sessions.json"), json.dumps(settings))
        env = dict(os.environ, HOME=self.home, LANE=lane, ARGS=self.args, PATH=self.bin + ":" + os.environ["PATH"], **more)
        script = 'eval "$(sed \'/^case "${1:-}" in/,$d\' run-queue.sh)"; session "Do the task." ' + label
        r = subprocess.run(["/bin/bash", "-c", script, "./run-queue.sh"], cwd=self.tools, env=env, capture_output=True, text=True)
        with open(self.args) as f:
            args = f.read().splitlines()
        with open(os.path.join(self.tools, "state", "queue.log")) as f:
            return r, args, f.read().splitlines()[-1]

    def test_the_lanes_model_and_effort_go_to_claude_and_its_line_says_them(self):
        r, args, line = self.session({"": {"model": "opus", "effort": "max", "workflows": False}})
        self.assertEqual(args[args.index("--model") + 1], "opus")
        self.assertEqual(args[args.index("--effort") + 1], "max")
        self.assertEqual(args[1], "Do the task.")                          # no workflows note
        self.assertRegex(line, r"  build session: READY abc1234 build · .* · opus · max · workflows off$")
        hows = [f for f in os.listdir(os.path.join(self.tools, "sessions")) if f.endswith(".how")]
        with open(os.path.join(self.tools, "sessions", hows[0])) as f:
            self.assertEqual(f.read(), "opus · max · workflows off\nrunner\n")       # its lane on the second line

    def test_the_default_model_passes_no_model_and_the_bug_runner_reads_its_own(self):
        settings = {"": {"model": "opus", "effort": "max"}, "bugs": {"model": "default", "effort": "low"}}
        _, args, line = self.session(settings, lane="bugs")
        self.assertNotIn("--model", args)
        self.assertEqual(args[args.index("--effort") + 1], "low")
        self.assertTrue(line.endswith("· default · low · workflows off"))
        os.remove(os.path.join(self.tools, "state", "sessions.json"))
        _, args, line = self.session(None)                                # nothing written: the defaults, Claude Code's own
        self.assertEqual((("--model" in args), ("--effort" in args)), (False, False))
        self.assertTrue(line.endswith("· default · default · workflows off"))
        _, args, _ = self.session({"": {"effort": "default"}})                # default picked: no --effort either
        self.assertNotIn("--effort", args)

    def test_the_tools_runner_reads_its_own_lane_runs_in_its_folder_and_its_parked_answer_is_a_result(self):
        folder = os.path.realpath(tempfile.mkdtemp(dir=self.home))
        settings = {"": {"model": "opus"}, "tools": {"model": "sonnet", "effort": "high"}}
        r, args, line = self.session(settings, lane="tools", SESSION_DIR=folder, ANSWER="PARKED the look is not settled")
        self.assertEqual((args[args.index("--model") + 1], args[args.index("--effort") + 1]), ("sonnet", "high"))
        with open(self.args + ".cwd") as f:
            self.assertEqual(os.path.realpath(f.read().strip()), folder)                  # its worktree, not ~/Workspace/pr-watch
        self.assertRegex(line, r"  build session: PARKED the look is not settled · .* · sonnet · high · workflows off$")
        hows = [f for f in os.listdir(os.path.join(self.tools, "sessions")) if f.endswith(".how")]
        with open(os.path.join(self.tools, "sessions", hows[0])) as f:
            self.assertEqual(f.read().splitlines()[1], "tools")

    def test_workflows_on_a_build_prompt_allows_one_workflow_for_its_review_and_no_other_session_gets_it(self):
        _, args, line = self.session({"": {"workflows": True}})
        prompt = "\n".join(args[1:args.index("--permission-mode")])
        self.assertIn("Do the task.\n\nWORKFLOWS ON, overrides step 4", prompt)
        self.assertIn("then one more that checks their findings", prompt)
        self.assertTrue(line.endswith("· default · default · workflows on"))
        _, args, _ = self.session({"": {"workflows": True}}, label="fix")
        self.assertNotIn("WORKFLOWS ON", "\n".join(args))


if __name__ == "__main__":
    unittest.main()
