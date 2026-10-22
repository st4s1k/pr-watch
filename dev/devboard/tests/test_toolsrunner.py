"""The tools runner (runner/tools-runner.sh loop, run by node: runner/ts/toolsloop.ts and toolsland.ts, the
real world in toolsworld.mjs; runner/tools-work.py): the tools are a pr-watch clone's dev/; work.md's first item (on
main as its origin has it) built by one session in a fresh worktree of the clone (../pr-watch-work/tools, the session
in its dev/), the runner's own check, one fix session, the item under Done with its commit, both pushed to main, the
clone taking main (or waiting, its own edits in the way), a park under "Waiting for the maintainer" (pushed) with its
branch kept, a rebase on a main that moved, the restart after runner files, the tools' inbox put in work.md and
work.md groomed (an item written as a bullet numbered), pushed alone, a Queue line it cannot read said (never
"empty"), no node said. Each test runs the loop for one item: the fake claude presses STOP-tools as it runs. The parts
on made-up worlds: runner/ts/tests/toolsloop and toolsland.test.mjs. Everything in a temp HOME: a made-up pr-watch
clone and its bare origin (the tools' check.sh a fake that fails while a file BROKEN is there, each run counted, main
moved on the origin while it runs when a test says so), a fake claude first on PATH that follows a plan, a fake tmux
that starts nothing. Never the live folder, its state/ or sessions/.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

import cleanup

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
WORK_TOOL = os.path.join(TOOLS, "runner", "tools-work.py")

WORK = """# Tools queue

Intro.

## Queue (in order)

1. **First item.** *(S · feature)* Build the first thing.
   More words.
2. **Second item.** *(M · feature)* Text.

## Done

- **Old.** *(S · bug)* abc1234: before.
"""

CHECK = """#!/bin/bash
cd "$(dirname "$0")/.."
echo checked >> "$HOME/checks"
if [ -n "${MOVE_MAIN:-}" ] && [ ! -f "$HOME/moved" ]; then   # main gains $MOVE_MAIN on the origin while the first
  touch "$HOME/moved"; set -- $MOVE_MAIN                    # check runs: a tools file changed, or "<from> <to>" moved
  other="$HOME/other"; git clone -q "$ORIGIN" "$other"; o="$other/dev"
  if [ $# = 2 ]; then mkdir -p "$o/$(dirname "$2")"; git -C "$o" mv "$1" "$2"; else echo "changed on main" >> "$o/$1"; git -C "$o" add -- "$1"; fi
  git -C "$o" commit -q -m "Main moved"; git -C "$o" push -q origin HEAD:main
fi
[ -f BROKEN ] && { echo "FAIL  tests"; echo "FAILED: tests"; exit 1; }
echo "ALL BOARD CHECKS PASSED (fake)"
"""

# The fake claude: one step of $PLAN a call ("build <file>", "broken <file>", "fix", "noop", "park <why>", "nothing",
# "moves <file> <file on main>"), its call (cwd, argv) in $CALLS, Claude Code's stream on stdout; $STOP_FILE pressed
# (a loop ends after its item)
CLAUDE = r"""#!/usr/bin/python3
import json, os, subprocess, sys
os.environ.get("STOP_FILE") and open(os.environ["STOP_FILE"], "a").close()
lines = open(os.environ["PLAN"]).read().splitlines()
open(os.environ["PLAN"], "w").write("".join(l + "\n" for l in lines[1:]))
with open(os.environ["CALLS"], "a") as f:
    f.write(json.dumps({"cwd": os.getcwd(), "argv": sys.argv[1:]}) + "\n")
def git(*a, cwd="."):
    return subprocess.run(["git", "-C", cwd, *a], capture_output=True, text=True, check=True).stdout.strip()
def commit(files, cwd=".", subject="The item", body="What it did, in *plain* words.\n\nCo-Authored-By: Someone <s@example.com>"):
    for path, text in files.items():
        full = os.path.join(cwd, path)
        if text is None:
            os.remove(full)
            continue
        os.makedirs(os.path.dirname(full), exist_ok=True)
        open(full, "w").write(text)
    git("add", "-A", cwd=cwd)
    git("commit", "-q", "-m", subject + "\n\n" + body, cwd=cwd)
    return git("rev-parse", "HEAD", cwd=cwd)
kind, _, arg = (lines[0] if lines else "nothing").partition(" ")
result = None
if kind == "build":
    result = "READY " + commit({arg: "built\n"}) + " The item"
elif kind == "broken":
    result = "READY " + commit({arg: "built\n", "BROKEN": "x\n"}) + " The item"
elif kind == "fix":
    result = "READY " + commit({"BROKEN": None}, subject="Fix the check") + " fix"
elif kind == "noop":
    result = "READY " + git("rev-parse", "HEAD") + " fix"
elif kind == "park":
    result = "PARKED " + arg
elif kind == "plan":                                   # a plan session: the plan to the path its prompt names
    import re
    path = re.search(r"Write the plan to (\S+\.md)", " ".join(sys.argv[1:])).group(1)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(arg + "\n")
    result = "READY " + path
elif kind == "moves":
    mine, theirs = arg.split()
    other = os.path.join(os.environ["HOME"], "other-" + str(os.getpid()))
    subprocess.run(["git", "clone", "-q", os.environ["ORIGIN"], other], check=True)
    commit({theirs: "main\n"}, cwd=os.path.join(other, "dev"), subject="Main moved", body="")
    git("push", "-q", "origin", "HEAD:main", cwd=other)
    result = "READY " + commit({mine: "built\n"}) + " The item"
print(json.dumps({"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5"}))
if result:
    print(json.dumps({"type": "result", "result": result, "session_id": "s1"}))
"""

# The fake usage.py: --gate presses $GATE_STOP when set and exits $GATE_RC (0: open); --since says a cost
USAGE = """#!/usr/bin/python3
import os, sys
if sys.argv[1:2] == ["--gate"]:
    os.environ.get("GATE_STOP") and open(os.environ["GATE_STOP"], "a").close()
    sys.exit(int(os.environ.get("GATE_RC", "0")))
print("0.10 M units since " + sys.argv[-1] + " (1 replies)")
"""

TMUX = """#!/bin/bash
echo "$*" >> "$TMUX_LOG"
[ "$1" = has-session ] && { grep -qxF "$3" "$TMUX_ALIVE" 2>/dev/null; exit $?; }
exit 0
"""

PGREP = """#!/bin/bash
# the machine's real runners and sessions are no part of a test: only a process of the test's own HOME is seen
/usr/bin/pgrep -fl "$@" | grep -F "$HOME" | grep -qvF "/bin/pgrep"
"""


def write(path, text, mode=None):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)
    if mode:
        os.chmod(path, mode)


def task(prompt):
    """A session's task: its prompt without the screen rule every runner session gets after it (runner/ts/screen.ts)."""
    return prompt.split("\n\nNothing on the maintainer's screen ")[0]


def after_charter(prompt):
    """A session's prompt after runner/charter.md, which opens every runner session's prompt (runner/ts/session.ts)."""
    with open(os.path.join(TOOLS, "runner", "charter.md")) as f:
        charter = f.read().strip() + "\n\n"
    assert prompt.startswith(charter), prompt[:80]
    return prompt[len(charter):]


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, check=True).stdout.strip()


class Home(unittest.TestCase):
    """A temp HOME with the tools in a folder of their own beside ~/Workspace/pr-watch (a git repo on main, the clone
    named by PR_WATCH_REPO), and the fakes on PATH."""

    work_text = WORK                                     # the tools' work.md

    def setUp(self):
        self.home = os.path.realpath(cleanup.temp_folder(self))                             # /private/var: as the scripts see it
        self.t = os.path.join(self.home, "Workspace", "pr-watch-tools")
        self.wt = os.path.join(self.home, "Workspace", "pr-watch-work", "tools")   # the tools runner's work folder
        os.makedirs(os.path.join(self.home, "Workspace", "pr-watch"))
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.t, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(TOOLS, "usage"), os.path.join(self.t, "usage"), ignore=shutil.ignore_patterns("*.json"))
        shutil.copy(os.path.join(TOOLS, "run-queue.sh"), self.t)
        shutil.copytree(os.path.join(TOOLS, "devboard", "hooks"), os.path.join(self.t, "devboard", "hooks"))   # the state
        # files' description, which the runner's parts in TypeScript share with the board (runner/ts/)
        write(os.path.join(self.t, "work.md"), self.work_text)
        write(os.path.join(self.t, "state", "sessions.json"),            # every build on Opus: no retry on Opus after a
              json.dumps({lane: {"plan": {"model": "opus"}, "build": {"model": "opus"}} for lane in ("", "bugs", "tools")}))   # failed
        # build or fix, unless a test says so (the default is Sonnet: specs/plan-build-split.md)
        write(os.path.join(self.t, "devboard", "check.sh"), CHECK, 0o755)
        write(os.path.join(self.t, ".gitignore"), "state/\nsessions/\n")
        self.env = dict(os.environ, HOME=self.home, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t",
                        GIT_COMMITTER_EMAIL="t@t", PLAN=os.path.join(self.home, "plan"), CALLS=os.path.join(self.home, "calls"),
                        TMUX_LOG=os.path.join(self.home, "tmux.log"), TMUX_ALIVE=os.path.join(self.home, "alive"), TOOLS=self.t,
                        PR_WATCH_REPO=os.path.join(self.home, "Workspace", "pr-watch"),     # the clone, and its work folders
                        PR_WATCH_WORK=os.path.join(self.home, "Workspace", "pr-watch-work"),  # (runner/paths.py)
                        PATH=os.path.join(self.home, "bin") + ":" + os.environ["PATH"])
        for name in ("LANE", "SESSION_DIR", "T", "S", "LOG", "TAG", "DEV", "REPO", "TEST", "W", "FIX", "SHIPPED", "STOP", "HELD",
                     "FIRST", "WHO"):                                                    # a runner's own session may have them
            self.env.pop(name, None)
        write(os.path.join(self.home, "bin", "claude"), CLAUDE, 0o755)
        write(os.path.join(self.home, "bin", "tmux"), TMUX, 0o755)
        write(os.path.join(self.home, "bin", "pgrep"), PGREP, 0o755)
        self.assertEqual(shutil.which("tmux", path=self.env["PATH"]), os.path.join(self.home, "bin", "tmux"))   # never the real one
        git(self.t, "init", "-q", "-b", "main")
        git(self.t, "add", "-A")
        git(self.t, "commit", "-q", "-m", "start")
        write(os.path.join(self.t, "state", "health.json"),
              json.dumps({"green": True, "at": time.strftime("%Y-%m-%dT%H:%M:%S"), "failing": [], "red_since": None}))

    def run_queue(self, *args, **env):
        """run-queue.sh <args>, as the maintainer, the board or a tmux session runs it: by node (runner/ts/cli.mjs)."""
        return cleanup.run(self, ["/bin/bash", "./run-queue.sh", *args], cwd=self.t,
                           env=dict(self.env, **env))                   # a wait that never ends fails, not hangs

    def part(self, *args, **env):
        """One of the runner's parts alone (node runner/ts/cli.mjs <args>), node found as run-queue.sh finds it."""
        return cleanup.run(self, ["/bin/bash", "-c", 'T="$PWD"; . runner/ts.sh; run_node "$@"', "part", *args], cwd=self.t,
                           env=dict(self.env, **env))

    def ok(self, ran):
        """<ran> exited 0: its output, else its errors and queue.log said."""
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr + self.log())
        return ran

    def fake_usage(self):
        """usage.py: its gate open, unless $GATE_RC; $GATE_STOP pressed at each gate (a loop's nap ends at once)."""
        write(os.path.join(self.t, "usage", "usage.py"), USAGE, 0o755)

    def plan(self, *steps):
        write(self.env["PLAN"], "".join(s + "\n" for s in steps))

    def main_work(self):
        return git(self.t, "show", "main:work.md")

    def log(self):
        try:
            with open(os.path.join(self.t, "state", "queue.log")) as f:
                return f.read()
        except OSError:
            return ""

    def flight(self):
        try:
            with open(os.path.join(self.t, "state", "tools-flight.json")) as f:
                return json.load(f)
        except OSError:
            return None

    def checks(self):
        """How many times check.sh ran."""
        with open(os.path.join(self.home, "checks")) as f:
            return len(f.read().splitlines())

    def calls(self):
        with open(self.env["CALLS"]) as f:
            return [json.loads(l) for l in f]

    def tmux(self):
        try:
            with open(self.env["TMUX_LOG"]) as f:
                return f.read()
        except OSError:
            return ""

    def bare_path(self):
        """PATH with the fakes and the system's own folders: no node on it."""
        bare = os.path.join(self.home, "bin") + ":/usr/bin:/bin"
        if shutil.which("node", path=bare):
            self.skipTest("a node in /usr/bin or /bin")
        if any(os.path.exists(p) for p in ("/opt/homebrew/bin/node", "/usr/local/bin/node")):
            self.skipTest("a node from Homebrew comes before nvm's")
        return bare


class ToolsHome(Home):
    """A temp HOME with a pr-watch clone at ~/Workspace/pr-watch whose dev/ holds the tools (Home's), its bare origin,
    its work folders in ~/Workspace/pr-watch-work, and the fakes on PATH."""

    def setUp(self):
        super().setUp()
        made = self.t
        self.repo = os.path.join(self.home, "Workspace", "pr-watch")
        self.origin = os.path.join(self.home, "origin.git")
        self.t = os.path.join(self.repo, "dev")
        self.wt = os.path.join(self.home, "Workspace", "pr-watch-work", "tools")
        shutil.copytree(made, self.t, ignore=shutil.ignore_patterns(".git"))
        write(os.path.join(self.t, ".gitignore"), "state/\nsessions/\ninbox/\n/queue/\n")
        write(os.path.join(self.repo, "WORK.md"), "# pr-watch\n")                     # pr-watch's own file
        git(self.repo, "init", "-q", "-b", "main")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "start")
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", self.origin], check=True)
        git(self.repo, "remote", "add", "origin", self.origin)
        git(self.repo, "push", "-q", "-u", "origin", "main")
        self.env.update(TOOLS=self.t, ORIGIN=self.origin)

    def pushed(self, files, message):
        """<files> (paths from the tools root: text) committed in the clone and pushed: main moves on the origin."""
        for path, text in files.items():
            write(os.path.join(self.t, path), text)
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", message)
        git(self.repo, "push", "-q", "origin", "main")

    def main_work(self):
        return git(self.origin, "show", "main:dev/work.md")

    def queued(self, lane="tools"):
        """The item files in the queue folder (dev/queue/<lane>/), by name."""
        folder = os.path.join(self.t, "queue", lane)
        return sorted(os.listdir(folder)) if os.path.isdir(folder) else []

    def in_queue(self, name, text):
        """An item file written by hand in the queue folder (made first): the runner commits it and takes it."""
        subprocess.run(["/usr/bin/python3", os.path.join(self.t, "runner", "queuedir.py"), "ensure"], env=self.env, check=True,
                       capture_output=True)
        write(os.path.join(self.t, "queue", "tools", name), text)

    def done_file(self, name):
        with open(os.path.join(self.t, "queue", "done", "tools", name)) as f:
            return f.read()

    def main_log(self, n, ref="main"):
        return git(self.origin, "log", "--format=%s", f"-{n}", ref).splitlines()

    def short(self, ref):
        return git(self.origin, "rev-parse", "--short", ref)


class Loop(ToolsHome):
    """One pass of tools-runner.sh loop: the fake claude presses STOP-tools, so the loop ends after its item."""

    def setUp(self):
        super().setUp()
        self.fake_usage()
        write(os.path.join(self.t, "state", ".groom-tools.lock"), str(os.getpid()))   # a groom lock held: no groom session
        self.env.update(STOP_FILE=os.path.join(self.t, "state", "STOP-tools"))

    def loop(self, **env):
        self.env.update(env)
        r = cleanup.run(self, ["/bin/bash", "runner/tools-runner.sh", "loop"], cwd=self.t, env=self.env)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(self.log().endswith("[tools] stopped (STOP-tools file)\n"), self.log())
        self.assertFalse(os.path.exists(self.env["STOP_FILE"]))
        return r


class Built(Loop):
    def test_an_item_is_built_in_its_worktree_checked_put_under_done_pushed_and_taken_by_the_clone(self):
        self.plan("build devboard/x.ts")
        self.loop()
        built = self.short("main~1")
        self.assertEqual(self.main_log(3), [f"work.md: First item. done ({built})", "The item",
                                            "work.md: the Queue moved to dev/queue/tools/"])                  # on GitHub
        self.assertEqual(git(self.repo, "rev-parse", "main"), git(self.origin, "rev-parse", "main"))   # the clone took it
        work = self.main_work()
        self.assertNotIn("Queue (in order)", work)                                           # the queue is the folder now
        self.assertTrue(work.endswith(f"- **First item.** *(S · feature)* {built}: What it did, in *plain* words."))   # its trailer left out
        self.assertEqual(self.queued(), ["second-item.item"])                                # the built one moved to done/
        self.assertTrue(self.done_file("first-item.item").endswith(f"Done: {built}\n"))
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), f"done: First item. ({built})")
        self.assertFalse(os.path.exists(self.wt))                                           # the worktree and branch gone
        self.assertEqual(git(self.repo, "branch", "--list", "tools/*"), "")
        call = self.calls()[0]
        self.assertEqual(os.path.realpath(call["cwd"]), os.path.realpath(os.path.join(self.wt, "dev")))   # in its worktree's tools
        prompt = after_charter(call["argv"][1])
        self.assertTrue(prompt.startswith("You are the tools runner's build session"))       # never "a fresh pr-watch" (the
        self.assertIn("on branch tools/first-item", prompt)                                  # feature runner's build reader)
        self.assertIn(f"Your item: First item. Your item's text: {self.t}/queue/tools/first-item.item (read only); to change it",
                      task(prompt))
        f = self.flight()
        self.assertEqual((f["stage"], f["note"], f["by"], f["item"]), ("done", "the board reloads by itself", "runner", "First item."))
        log = self.log()
        for line in ("[tools] started: the queue folder, one item at a time", "[tools] start: First item.",
                     "[tools]   build session: READY", "[tools]   check passed (ALL BOARD CHECKS PASSED (fake))",
                     f"[tools]   pushed {built} to main"):
            self.assertIn(line, log)
        hows = [n for n in os.listdir(os.path.join(self.t, "sessions")) if n.endswith(".how")]
        with open(os.path.join(self.t, "sessions", hows[0])) as h:
            self.assertEqual(h.read().splitlines()[1], "tools")                              # the lane's settings, its .how
        self.assertNotIn("pr-watch-restart", self.tmux())                                    # board files: no restart
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".tools-land.lock")))  # let go
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".ship.lock")))
        self.assertEqual(git(self.origin, "tag"), "")                                         # a tools change: no release

    def test_runner_files_restart_every_runner_that_runs_and_the_item_is_live_once_they_did(self):
        # STOP-tools, pressed by the fake claude, is there before the restart: the tools runner stays stopped
        write(self.env["TMUX_ALIVE"], "pr-watch-queue\npr-watch-tools-runner\n")
        self.plan("build runner/new.py")
        self.loop()
        state = os.path.join(self.t, "state")
        self.assertIn("new-session -d -s pr-watch-restart LANE= " + self.t + "/run-queue.sh restart-wait", self.tmux())
        for name in ("STOP", ".restart-pr-watch-queue"):
            self.assertTrue(os.path.exists(os.path.join(state, name)), name)
        self.assertFalse(os.path.exists(os.path.join(state, "STOP-bugs")))                   # not running: left as it is
        self.assertFalse(os.path.exists(os.path.join(state, ".restart-pr-watch-tools-runner")))  # stopped: stays so
        self.assertEqual((self.flight()["stage"], self.flight()["note"]), ("live", "waits for the runners' restart, each after its item"))
        self.assertIn("[tools]   restart on the new files (restarts after its item: pr-watch-queue · stays stopped: "
                      "pr-watch-tools-runner)\n", self.log())
        os.remove(os.path.join(state, ".restart-pr-watch-queue"))                            # restarted: live at the next
                                                                                             # pass (its gate closed here)
        self.loop(GATE_RC="1", GATE_STOP=self.env["STOP_FILE"])
        self.assertEqual(self.flight()["stage"], "done")

    def test_a_failed_check_gets_one_fix_session_in_the_same_worktree(self):
        self.plan("broken devboard/y.ts", "fix")
        self.loop()
        calls = self.calls()
        self.assertTrue(after_charter(calls[1]["argv"][1]).startswith("You are the tools runner's fix session"))
        self.assertEqual(os.path.realpath(calls[1]["cwd"]), os.path.realpath(os.path.join(self.wt, "dev")))
        self.assertIn("devboard/check.sh failed (tests)", calls[1]["argv"][1])
        log = self.log()
        self.assertIn("[tools]   check failed: (tests)", log)
        self.assertIn("[tools]   fix session: READY", log)
        self.assertEqual(self.main_log(3)[1:], ["Fix the check", "The item"])
        self.assertIn("What it did, in *plain* words.", self.main_work())                      # the first commit's words

    def test_a_main_that_moved_meanwhile_is_built_on_by_a_rebase(self):
        self.plan("moves devboard/z.ts notes.md")
        self.loop()
        self.assertIn("[tools]   rebased on main", self.log())
        self.assertEqual(self.main_log(4), [f"work.md: First item. done ({self.short('main~1')})", "The item", "Main moved",
                                            "work.md: the Queue moved to dev/queue/tools/"])

    def test_main_gaining_only_work_md_after_the_check_passed_lands_with_no_new_check(self):
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="work.md")
        self.assertEqual(self.checks(), 1)
        self.assertIn("[tools]   no new check: since it passed, main gained only words or pr-watch's own files", self.log())
        self.assertEqual(self.main_log(3)[1:], ["The item", "Main moved"])
        self.assertIn("changed on main", self.main_work())

    def test_main_gaining_a_runner_file_after_the_check_passed_checks_again(self):
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="runner/new.py")
        self.assertEqual(self.checks(), 2)
        self.assertNotIn("no new check", self.log())
        self.assertEqual(self.main_log(3)[1:], ["The item", "Main moved"])

    def test_main_moving_a_code_file_into_notes_after_the_check_passed_checks_again(self):
        self.pushed({"devboard/old.ts": "export const old = 1\n"}, "old")
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="devboard/old.ts notes/old.ts")
        self.assertEqual(self.checks(), 2)                                                   # the code is gone from devboard/
        self.assertEqual(self.main_log(3)[1:], ["The item", "Main moved"])

    def test_the_clone_takes_main_later_while_its_own_edits_are_in_the_way_and_names_them(self):
        self.plan("build devboard/x.ts")
        write(os.path.join(self.t, "devboard", "x.ts"), "mine, not committed\n")
        self.loop()
        waits = "your edits to dev/devboard/x.ts in the clone"
        self.assertEqual((self.flight()["stage"], self.flight()["note"]), ("live", "waits: " + waits))
        self.assertIn(f"[tools]   the clone takes it later: {waits}\n", self.log())
        self.assertEqual(self.main_log(2)[1], "The item")                                    # on main all the same
        self.assertEqual(git(self.repo, "log", "--format=%s", "-1", "main"), "start")       # the clone left as it is
        os.remove(os.path.join(self.t, "devboard", "x.ts"))
        self.loop(GATE_RC="1", GATE_STOP=self.env["STOP_FILE"])                              # the next pass: taken
        self.assertEqual(git(self.repo, "rev-parse", "main"), git(self.origin, "rev-parse", "main"))
        self.assertEqual(self.flight()["stage"], "done")


class Planned(Loop):
    """Plan and build (specs/plan-build-split.md): an M item has a plan session first, a build on Sonnet that parks gets
    one more on Opus, high."""

    work_text = WORK.replace("First item.** *(S", "First item.** *(M")

    def sessions(self, plan="opus", build="sonnet"):
        write(os.path.join(self.t, "state", "sessions.json"), json.dumps({"tools": {
            "plan": {"model": plan, "effort": "by-size"}, "build": {"model": build, "effort": "by-size"}}}))

    def test_an_m_item_has_a_plan_session_first_on_the_plan_line_and_the_build_follows_the_plan_on_the_build_line(self):
        self.sessions()
        self.plan("plan 1. devboard/x.ts: add it. 2. its test.", "build devboard/x.ts")
        self.loop()
        plan, build = self.calls()
        arg = lambda call, name: call["argv"][call["argv"].index(name) + 1]
        self.assertEqual((arg(plan, "--model"), arg(plan, "--effort")), ("opus", "high"))     # by size: M is high
        self.assertEqual((arg(build, "--model"), arg(build, "--effort")), ("sonnet", "high"))
        self.assertIn("RUNNER NOTE: you plan for the tools runner", plan["argv"][1])
        self.assertIn("PLAN NOTE", build["argv"][1])
        self.assertIn("1. devboard/x.ts: add it. 2. its test.", build["argv"][1])             # the plan's text
        how = lambda label: next(open(os.path.join(self.t, "sessions", f)).read().splitlines()
                                 for f in os.listdir(os.path.join(self.t, "sessions")) if f.endswith(f"-{label}.txt.how"))
        self.assertEqual(how("plan")[0], "plan · opus · high · workflows off")
        self.assertEqual(how("build")[0], "build · sonnet · high · workflows off")
        self.assertTrue(how("build")[3].endswith("-plan.txt"))                                # the build names its plan
        self.assertIn("First item.", self.main_work().split("## Done")[1])                    # landed

    def test_a_build_on_sonnet_that_parks_gets_one_more_on_opus_high_in_a_fresh_worktree(self):
        self.sessions(build="sonnet")
        self.plan("plan the steps", "park not sure", "build devboard/x.ts")
        self.loop()
        calls = self.calls()
        self.assertEqual(len(calls), 3)                                                       # plan, build, retry
        retry = calls[2]["argv"]
        self.assertEqual((retry[retry.index("--model") + 1], retry[retry.index("--effort") + 1]), ("opus", "high"))
        self.assertIn("one more, on Opus, high", self.log())
        self.assertIn("First item.", self.main_work().split("## Done")[1])                    # the retry's work landed
        self.assertEqual(git(self.repo, "branch", "--list", "tools/*"), "")

    def test_a_build_already_on_opus_that_parks_is_parked_at_once(self):
        self.sessions(build="opus")
        self.plan("plan the steps", "park the look is open")
        self.loop()
        self.assertEqual(len(self.calls()), 2)                                                # plan, build: no retry
        self.assertIn("the build session says: the look is open", " ".join(self.main_work().split("## Waiting for the maintainer")[1].split()))


class Parked(Loop):
    def test_still_failing_after_its_fix_session_the_item_waits_for_the_maintainer_its_branch_kept(self):
        self.plan("broken devboard/y.ts", "noop")
        self.loop()
        work = self.main_work()
        queue, waiting = work.split("## Waiting for the maintainer")
        self.assertEqual(self.queued(), ["second-item.item"])                                # its file left the queue folder
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "parked: First item.")
        self.assertIn("## Done", waiting)                                                    # made after the Queue
        self.assertIn("- **First item.** *(S · feature)* Parked by the tools runner on ", waiting)
        self.assertIn("devboard/check.sh failed (tests) after a fix session", " ".join(waiting.split()))
        self.assertIn("Its branch: tools/first-item", " ".join(waiting.split()))
        self.assertIn("The item: Build the first thing. More words.", " ".join(waiting.split()))
        self.assertEqual(git(self.repo, "log", "--format=%s", "-1", "tools/first-item"), "The item")   # kept for a look
        self.assertEqual(self.main_log(1), ["work.md: parked First item."])                  # pushed
        self.assertFalse(os.path.exists(self.wt))
        self.assertIsNone(self.flight())                                                     # nothing in flight
        self.assertIn('[tools]   parked "First item."', self.log())

    def test_a_session_that_asks_parks_its_item_with_its_words_and_no_empty_branch(self):
        self.plan("park the look is not settled: two mockups wait")
        self.loop()
        waiting = self.main_work().split("## Waiting for the maintainer")[1]
        self.assertIn("the build session says: the look is not settled: two mockups wait. Nothing was committed.", " ".join(waiting.split()))
        self.assertEqual(git(self.repo, "branch", "--list", "tools/*"), "")

    def test_a_clash_with_main_parks_it(self):
        self.plan("moves devboard/z.ts devboard/z.ts")
        self.loop()
        self.assertIn("it clashes with main (devboard/z.ts): rebase it by hand", " ".join(self.main_work().split()))
        self.assertEqual(len(self.calls()), 1)                                               # no fix session for a clash

    def test_a_session_with_no_answer_parks_it_and_a_parked_branch_name_is_never_taken_again(self):
        git(self.repo, "branch", "tools/first-item")                                        # a parked one keeps it
        self.plan("nothing")
        self.loop()
        self.assertIn("on branch tools/first-item-2", self.calls()[0]["argv"][1])
        self.assertIn("the build session did not finish (no result line)", " ".join(self.main_work().split()))


class Pass(Loop):
    def test_stop_tools_ends_the_loop_at_its_top(self):
        write(self.env["STOP_FILE"], "")
        self.loop()
        self.assertRegex(self.log(), r"\[tools\] started: .*\n.*\[tools\] stopped \(STOP-tools file\)\n$")

    def test_the_first_item_is_read_from_the_queue_folder_a_wrapped_title_whole(self):
        self.in_queue("wrapped.item", "**A title that runs\n   onto its next line.** *(S · bug)* x\n")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] start: A title that runs onto its next line.\n", self.log())

    def test_the_queue_is_one_file_per_item_in_the_queue_rules_order_not_work_mds_list(self):
        self.in_queue("big.item", "**Big.** *(M · feature)* x\nConfirmed: the maintainer, 2026-10-22: \"yes\".\n")
        self.in_queue("small.item", "**Small.** *(S · bug)* x\n")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] start: Small.\n", self.log())                                 # S first, whatever the file names
        self.assertNotIn("First item", self.log())                                           # work.md's own Queue is not read
        self.assertNotIn("the Queue moved", self.log())                                      # a folder with files: not moved again

    def test_a_file_written_by_hand_is_committed_on_the_queue_branch_and_built(self):
        self.in_queue("by-hand.item", "**By hand.** *(S · bug)* x\n")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] start: By hand.\n", self.log())
        self.assertIn("queue: added by hand: by-hand.item", git(self.origin, "log", "--format=%s", "queue"))
        self.assertEqual(git(self.origin, "log", "-1", "--format=%s", "queue"), "parked: By hand.")

    def test_work_mds_queue_and_the_tools_inbox_move_into_the_folder_once_at_the_start_main_gets_one_commit(self):
        write(os.path.join(self.t, "inbox", "tools", "01-new.item"), "**New one.** *(S · bug)* From the inbox.\n")
        write(os.path.join(self.t, "inbox", "tools", "remove-second.txt"), "Second item\n")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] the tools' queue moved from work.md to dev/queue/tools/\n", self.log())
        self.assertEqual(self.main_log(2)[1], "work.md: the Queue moved to dev/queue/tools/")
        self.assertNotIn("Queue (in order)", self.main_work())
        self.assertIn("[tools] start: New one.\n", self.log())                                # S · bug: first by the rule
        self.assertEqual(self.queued(), ["first-item.item"])                                  # New one. parked, Second removed
        self.assertEqual(sorted(os.listdir(os.path.join(self.t, "inbox", "tools", "done"))), ["01-new.item", "remove-second.txt"])

    def test_a_queue_of_two_bullet_items_is_moved_as_two_files_and_its_first_one_built(self):
        self.pushed({"work.md": "## Queue (in order)\n\n- **First bullet.** *(S · bug)* x\n  more.\n"
                                "- **Second bullet.** *(S · bug)* y\n\n## Done\n"}, "bullets")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] the tools' queue moved from work.md to dev/queue/tools/\n", self.log())
        self.assertIn("[tools] start: First bullet.\n", self.log())
        self.assertEqual(self.queued(), ["second-bullet.item"])
        self.assertNotIn("is empty", self.log())

    def test_a_file_it_cannot_read_is_said_never_empty(self):
        self.in_queue("unreadable.item", "**No number.** *(S · bug)* x\n**Never closes *(S · bug)* y\n")
        self.in_queue("broken.item", "**No end *(S · bug)* x\n")
        self.loop(GATE_STOP=self.env["STOP_FILE"])
        self.assertIn("[tools] the tools' queue has a file it cannot read as an item (its first line begins \"**<title>**\"): "
                      "broken.item\n", self.log())
        self.assertNotIn("is empty", self.log())

    def test_an_empty_queue_waits_said_once(self):
        self.pushed({"work.md": "## Queue (in order)\n\n## Done\n"}, "empty")
        self.loop(GATE_STOP=self.env["STOP_FILE"])
        self.assertIn("[tools] the tools' queue is empty: waiting for an item\n", self.log())
        self.assertTrue(os.path.exists(os.path.join(self.t, "state", ".tools-idle")))

    def test_no_node_is_said_and_nothing_runs(self):
        r = cleanup.run(self, ["/bin/bash", "runner/tools-runner.sh", "loop"], cwd=self.t, env=dict(self.env, PATH=self.bare_path()))
        self.assertEqual(r.returncode, 1)
        self.assertIn("[tools] no node that runs TypeScript (22.18 or newer): loop did not run\n", self.log())
        self.assertEqual(self.calls() if os.path.exists(self.env["CALLS"]) else [], [])

    def test_anything_but_loop_says_what_it_does(self):
        r = cleanup.run(self, ["/bin/bash", "runner/tools-runner.sh", "start"], cwd=self.t, env=self.env)
        self.assertEqual(r.returncode, 2)
        self.assertIn("tools-runner.sh loop      the loop", r.stdout)


class Work(unittest.TestCase):
    """runner/tools-work.py on made-up work.md files."""

    def run_tool(self, *args, text=WORK):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "work.md")
            write(path, text)
            r = subprocess.run([sys.executable, WORK_TOOL, args[0], path, *args[1:]], capture_output=True, text=True)
            with open(path) as f:
                return r.returncode, f.read()

    def test_done_moves_the_item_to_the_end_of_done_and_renumbers_the_queue(self):
        rc, text = self.run_tool("done", "First item.", "abc1234", "It works now.")
        self.assertEqual(rc, 0)
        self.assertIn("## Queue (in order)\n\n1. **Second item.** *(M · feature)* Text.\n\n## Done", text)
        self.assertTrue(text.endswith("- **Old.** *(S · bug)* abc1234: before.\n- **First item.** *(S · feature)* abc1234: It works now.\n"))

    def test_done_for_an_item_gone_from_the_queue_still_says_it_is_done(self):
        rc, text = self.run_tool("done", "Not there", "abc1234", "Built anyway.")
        self.assertEqual(rc, 1)
        self.assertIn("- **Not there** abc1234: Built anyway.", text)

    def test_park_puts_it_under_waiting_made_after_the_queue_then_added_to(self):
        rc, text = self.run_tool("park", "Second item", "a clash", "none")
        self.assertEqual(rc, 0)
        self.assertRegex(text, r"## Queue \(in order\)\n\n1\. \*\*First item\.\*\*[^#]*\n\n## Waiting for the maintainer\n\n- \*\*Second item\.\*\* "
                               r"\*\(M · feature\)\* Parked by the tools runner on [0-9-]+ [0-9:]+: a clash\. Nothing was committed\.\s+"
                               r"Back\s+into the queue \(runner/queue-add\.py --lane tools\) once settled\. The item: Text\.\n\n## Done")
        rc, again = self.run_tool("park", "First item.", "no answer", "tools/first-item", text=text)
        self.assertEqual(again.count("Parked by the tools runner"), 2)
        self.assertIn("## Queue (in order)\n\n## Waiting", again)

    def test_unqueue_takes_the_queue_section_out_whole_and_keeps_the_other_sections(self):
        rc, text = self.run_tool("unqueue")
        self.assertEqual(rc, 0)
        self.assertNotIn("Queue (in order)", text)
        self.assertNotIn("Second item", text)
        self.assertIn("## Done\n", text)
        self.assertEqual(self.run_tool("unqueue", text=text)[1], text)                # again: nothing left to take

    def test_done_with_no_queue_at_all_writes_its_done_line_and_succeeds_the_queue_being_a_folder(self):
        _, bare = self.run_tool("unqueue")
        rc, text = self.run_tool("done", "First item.", "abc1234", "It works now.", text=bare)
        self.assertEqual(rc, 0)
        self.assertTrue(text.rstrip().endswith("- **First item.** abc1234: It works now."), text)

    def test_done_takes_the_title_and_tag_from_the_items_file_when_the_queue_has_no_such_item(self):
        _, bare = self.run_tool("unqueue")
        with tempfile.TemporaryDirectory() as d:
            item = os.path.join(d, "x.item")
            write(item, "**A `quoted` title.** *(M · feature)* Its words.\n")
            rc, text = self.run_tool("done", "A quoted title", "abc1234", "Built.", item, text=bare)
        self.assertEqual(rc, 0)
        self.assertTrue(text.rstrip().endswith("- **A `quoted` title.** *(M · feature)* abc1234: Built."), text)

    def test_park_takes_the_items_words_from_its_file_when_no_queue_item_has_the_title(self):
        _, bare = self.run_tool("unqueue")
        with tempfile.TemporaryDirectory() as d:
            item = os.path.join(d, "x.item")
            write(item, "**A queued file.** *(M · feature)* Its words.\n   More words.\n   Queued: 2026-10-22 10:00\n")
            rc, text = self.run_tool("park", "A queued file.", "a clash", "tools/a-queued-file", item, text=bare)
        self.assertEqual(rc, 0)
        self.assertRegex(" ".join(text.split()), r"## Waiting for the maintainer - \*\*A queued file\.\*\* \*\(M · feature\)\* Parked by the "
                                                 r"tools runner on [0-9-]+ [0-9:]+: a clash\. Its branch: tools/a-queued-file .* The item: Its words\. "
                                                 r"More words\. Queued: 2026-10-22 10:00")
        rc, nothing = self.run_tool("park", "Not anywhere", "why", "none", "/no/such/file", text=bare)
        self.assertEqual((rc, nothing), (1, bare))                                    # no title, no file: nothing written
        self.assertLess(text.index("## Waiting for the maintainer"), text.index("## Done"))   # no Queue to follow: before Done

    def said(self, how, text):
        return subprocess.run([sys.executable, WORK_TOOL, how, "-"], input=text, capture_output=True, text=True).stdout

    def test_first_skips_an_item_whose_title_never_closes_and_unread_names_it(self):
        text = "## Queue (in order)\n\n1. **No end x\n2. **Second.** *(S · bug)* y\n"
        self.assertEqual(self.said("first", text), "Second.\n")
        self.assertEqual(self.said("unread", text), "1. **No end x\n")

    def test_text_is_the_first_readable_items_whole_text_on_one_line_and_nothing_when_empty(self):
        text = ("## Queue (in order)\n\n1. **No end x\n2. **Parts.** *(S · bug)* Built in two\n   parts. Part 1 built.\n\n"
                "3. **Next.** y\n")
        self.assertEqual(self.said("text", text), "2. **Parts.** *(S · bug)* Built in two parts. Part 1 built.\n")
        self.assertEqual(self.said("text", "## Queue (in order)\n\n## Done\n"), "\n")
        self.assertEqual(self.said("text", "# Work\n"), "\n")

    def test_unread_names_a_line_outside_any_item_and_nothing_when_each_line_is_read(self):
        glued = "## Queue (in order)\n\n1. **One.** *(S · bug)* x\n   more\n**Glued.** *(S · bug)* y\n"
        self.assertEqual(self.said("unread", glued), "**Glued.** *(S · bug)* y\n")
        self.assertEqual(self.said("unread", "## Queue (in order)\n\n- **Bullet.** x\n"), "- **Bullet.** x\n")
        self.assertEqual(self.said("unread", WORK), "\n")
        self.assertEqual(self.said("unread", "# Work\n"), "\n")

    def test_done_and_park_pass_an_item_whose_title_never_closes_and_keep_a_line_glued_under_theirs(self):
        text = "## Queue (in order)\n\n1. **No end x\n2. **Second.** *(S · bug)* y\n   more\n- **Glued y\n\n## Done\n"
        rc, done = self.run_tool("done", "Second.", "abc1234", "Built.", text=text)
        self.assertEqual(rc, 0)
        self.assertIn("## Queue (in order)\n\n1. **No end x\n- **Glued y\n\n## Done\n\n- **Second.** *(S · bug)* abc1234: Built.\n",
                      done)
        rc, parked = self.run_tool("park", "Second", "a clash", "none", text=text)
        self.assertEqual(rc, 0)
        self.assertIn("## Queue (in order)\n\n1. **No end x\n- **Glued y\n\n## Waiting for the maintainer\n", parked)
        first = "## Queue (in order)\n\n1. **One.** *(S · bug)* x\n- **Glued y\n2. **Two.** *(S · bug)* z\n"
        self.assertEqual(self.run_tool("done", "One.", "abc1234", "Built.", text=first)[1].split("## Done")[0],
                         "## Queue (in order)\n\n- **Glued y\n1. **Two.** *(S · bug)* z\n\n")

    def test_a_title_holding_a_bold_mark_after_a_space_is_read_whole_and_done(self):
        """2026-10-15: the title 'begins with "- **" is queued' was cut at its own "- **"; the runner could not find it
        to put it under Done, and built it again."""
        name = 'An inbox item whose first line begins with "- **" is queued, its "- " dropped, instead of refused.'
        text = f"## Queue (in order)\n\n1. **{name}** *(S · behaviour)* x\n2. **Next.** *(S · bug)* y\n\n## Done\n"
        self.assertEqual(self.said("first", text), name + "\n")
        rc, done = self.run_tool("done", name, "abc1234", "Built.", text=text)
        self.assertEqual(rc, 0)
        self.assertIn("## Queue (in order)\n\n1. **Next.** *(S · bug)* y\n\n## Done\n\n", done)
        self.assertIn(f"- **{name}** *(S · behaviour)* abc1234: Built.", " ".join(done.split()))   # wrapped at 120

    def test_park_of_an_item_not_in_the_queue_changes_nothing(self):
        self.assertEqual(self.run_tool("park", "Not there", "x", "none"), (1, WORK))


if __name__ == "__main__":
    unittest.main()
