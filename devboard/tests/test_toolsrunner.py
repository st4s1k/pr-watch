"""The tools runner (runner/tools-runner.sh loop, run by node: runner/ts/toolsloop.ts and toolsland.ts, the
real world in toolsworld.mjs; runner/tools-work.py): work.md's first item built by one session in a fresh worktree of
the tools' main, the runner's own check, one fix session, the fast-forward merge, the item under Done with its commit,
a park under "Waiting for the maintainer" with its branch kept, a rebase on a main that moved, the restart after runner
files, a merge that waits for the live folder's own edits, work.md groomed (an item written as a bullet numbered), a
Queue line it cannot read said (never "empty"), no node said. Each test runs the loop
for one item: the fake claude presses STOP-tools as it runs. The parts on made-up worlds: runner/ts/tests/toolsloop and
toolsland.test.mjs. Everything in a temp HOME: a made-up tools repo (its check.sh a fake that fails while a file
BROKEN is there, each run counted, main moved while it runs when a test says so), a fake claude first on PATH that follows a plan, a fake tmux that starts nothing. Never the live
folder, its state/ or sessions/.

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
if [ -n "${MOVE_MAIN:-}" ] && [ ! -f "$HOME/moved" ]; then   # main gains $MOVE_MAIN while the first check runs: a
  touch "$HOME/moved"; set -- $MOVE_MAIN                    # file changed, or "<from> <to>": a file moved
  if [ $# = 2 ]; then mkdir -p "$TOOLS/$(dirname "$2")"; git -C "$TOOLS" mv "$1" "$2"; else echo "changed on main" >> "$TOOLS/$1"; git -C "$TOOLS" add -- "$1"; fi
  git -C "$TOOLS" commit -q -m "Main moved"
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
elif kind == "moves":
    mine, theirs = arg.split()
    commit({theirs: "main\n"}, cwd=os.environ["TOOLS"], subject="Main moved", body="")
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
    """A temp HOME with the tools at ~/Workspace/pr-watch-tools, a git repo on main, and the fakes on PATH."""

    def setUp(self):
        self.home = os.path.realpath(tempfile.mkdtemp())                                  # /private/var: as the scripts see it
        self.t = os.path.join(self.home, "Workspace", "pr-watch-tools")
        self.wt = os.path.join(self.home, "Workspace", "pr-watch-work", "tools")   # the tools runner's work folder
        os.makedirs(os.path.join(self.home, "Workspace", "pr-watch"))
        shutil.copytree(os.path.join(TOOLS, "runner"), os.path.join(self.t, "runner"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(TOOLS, "usage"), os.path.join(self.t, "usage"), ignore=shutil.ignore_patterns("*.json"))
        shutil.copy(os.path.join(TOOLS, "run-queue.sh"), self.t)
        shutil.copytree(os.path.join(TOOLS, "devboard", "hooks"), os.path.join(self.t, "devboard", "hooks"))   # the state
        # files' description, which the runner's parts in TypeScript share with the board (runner/ts/)
        write(os.path.join(self.t, "work.md"), WORK)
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
        self.assertEqual(shutil.which("tmux", path=self.env["PATH"]), os.path.join(self.home, "bin", "tmux"))   # never the real one
        git(self.t, "init", "-q", "-b", "main")
        git(self.t, "add", "-A")
        git(self.t, "commit", "-q", "-m", "start")
        write(os.path.join(self.t, "state", "health.json"),
              json.dumps({"green": True, "at": time.strftime("%Y-%m-%dT%H:%M:%S"), "failing": [], "red_since": None}))

    def tearDown(self):
        shutil.rmtree(self.home)

    def run_queue(self, *args, **env):
        """run-queue.sh <args>, as the maintainer, the board or a tmux session runs it: by node (runner/ts/cli.mjs)."""
        return subprocess.run(["/bin/bash", "./run-queue.sh", *args], cwd=self.t, env=dict(self.env, **env),
                              capture_output=True, text=True, timeout=120)   # a wait that never ends fails, not hangs

    def part(self, *args, **env):
        """One of the runner's parts alone (node runner/ts/cli.mjs <args>), node found as run-queue.sh finds it."""
        return subprocess.run(["/bin/bash", "-c", 'T="$PWD"; . runner/ts.sh; run_node "$@"', "part", *args], cwd=self.t,
                              env=dict(self.env, **env), capture_output=True, text=True, timeout=120)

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


class Loop(Home):
    """One pass of tools-runner.sh loop: the fake claude presses STOP-tools, so the loop ends after its item."""

    def setUp(self):
        super().setUp()
        self.fake_usage()
        self.env.update(STOP_FILE=os.path.join(self.t, "state", "STOP-tools"))

    def loop(self, **env):
        self.env.update(env)
        r = subprocess.run(["/bin/bash", "runner/tools-runner.sh", "loop"], cwd=self.t, env=self.env, capture_output=True,
                           text=True, timeout=120)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertTrue(self.log().endswith("[tools] stopped (STOP-tools file)\n"), self.log())
        self.assertFalse(os.path.exists(self.env["STOP_FILE"]))
        return r


class Built(Loop):
    def test_an_item_is_built_in_its_worktree_checked_merged_and_put_under_done(self):
        self.plan("build devboard/x.ts")
        self.loop()
        built = git(self.t, "rev-parse", "--short", "main~1")
        self.assertEqual(git(self.t, "log", "--format=%s", "-3", "main").splitlines(),
                         [f"work.md: First item. done ({built})", "The item", "start"])        # a fast-forward, then work.md
        work = self.main_work()
        self.assertNotIn("**First item.**", work.split("## Done")[0])
        self.assertIn("1. **Second item.**", work)
        self.assertTrue(work.endswith(f"- **First item.** *(S · feature)* {built}: What it did, in *plain* words."))   # its trailer left out
        self.assertFalse(os.path.exists(self.wt))                                           # the worktree and branch gone
        self.assertEqual(git(self.t, "branch", "--list", "tools/*"), "")
        call = self.calls()[0]
        self.assertEqual(os.path.realpath(call["cwd"]), os.path.realpath(self.wt))           # the session ran in its worktree
        prompt = after_charter(call["argv"][1])
        self.assertTrue(prompt.startswith("You are the tools runner's build session"))       # never "a fresh pr-watch" (the
        self.assertIn("on branch tools/first-item", prompt)                                  # feature runner's build reader)
        self.assertTrue(task(prompt).endswith("Your item: First item."))
        f = self.flight()
        self.assertEqual((f["stage"], f["note"], f["by"], f["item"]), ("done", "the board reloads by itself", "runner", "First item."))
        log = self.log()
        for line in ("[tools] started: work.md's queue, one item at a time", "[tools] start: First item.",
                     "[tools]   build session: READY", "[tools]   check passed (ALL BOARD CHECKS PASSED (fake))",
                     f"[tools]   merged {built} into the tools' main"):
            self.assertIn(line, log)
        hows = [n for n in os.listdir(os.path.join(self.t, "sessions")) if n.endswith(".how")]
        with open(os.path.join(self.t, "sessions", hows[0])) as h:
            self.assertEqual(h.read().splitlines()[1], "tools")                              # the lane's settings, its .how
        self.assertNotIn("pr-watch-restart", self.tmux())                                    # board files: no restart
        self.assertFalse(os.path.exists(os.path.join(self.t, "state", ".tools-land.lock")))  # let go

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
        self.assertEqual(os.path.realpath(calls[1]["cwd"]), os.path.realpath(self.wt))
        self.assertIn("devboard/check.sh failed (tests)", calls[1]["argv"][1])
        log = self.log()
        self.assertIn("[tools]   check failed: (tests)", log)
        self.assertIn("[tools]   fix session: READY", log)
        self.assertEqual(git(self.t, "log", "--format=%s", "-3", "main").splitlines()[1:], ["Fix the check", "The item"])
        self.assertIn("What it did, in *plain* words.", self.main_work())                      # the first commit's words

    def test_a_main_that_moved_meanwhile_is_built_on_by_a_rebase(self):
        self.plan("moves devboard/z.ts notes.md")
        self.loop()
        self.assertIn("[tools]   rebased on main", self.log())
        self.assertEqual(git(self.t, "log", "--format=%s", "-4", "main").splitlines(),
                         [f"work.md: First item. done ({git(self.t, 'rev-parse', '--short', 'main~1')})", "The item", "Main moved", "start"])

    def test_main_gaining_only_work_md_after_the_check_passed_merges_with_no_new_check(self):
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="work.md")
        self.assertEqual(self.checks(), 1)
        self.assertIn("[tools]   no new check: since it passed, main gained only work.md, specs or notes", self.log())
        self.assertEqual(git(self.t, "log", "--format=%s", "-3", "main").splitlines()[1:], ["The item", "Main moved"])
        self.assertIn("changed on main", self.main_work())

    def test_main_gaining_a_runner_file_after_the_check_passed_checks_again(self):
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="runner/new.py")
        self.assertEqual(self.checks(), 2)
        self.assertNotIn("no new check", self.log())
        self.assertEqual(git(self.t, "log", "--format=%s", "-3", "main").splitlines()[1:], ["The item", "Main moved"])

    def test_main_moving_a_code_file_into_notes_after_the_check_passed_checks_again(self):
        write(os.path.join(self.t, "devboard", "old.ts"), "export const old = 1\n")
        git(self.t, "add", "-A")
        git(self.t, "commit", "-q", "-m", "old")
        self.plan("build devboard/x.ts")
        self.loop(MOVE_MAIN="devboard/old.ts notes/old.ts")
        self.assertEqual(self.checks(), 2)                                                   # the code is gone from devboard/
        self.assertEqual(git(self.t, "log", "--format=%s", "-3", "main").splitlines()[1:], ["The item", "Main moved"])

    def test_the_merge_waits_for_the_live_folders_own_edits_in_the_way_and_names_them(self):
        self.plan("build devboard/x.ts")
        write(os.path.join(self.t, "devboard", "x.ts"), "mine, not committed\n")
        p = subprocess.Popen(["/bin/bash", "runner/tools-runner.sh", "loop"], cwd=self.t, env=self.env,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        self.addCleanup(lambda: p.poll() is None and (os.killpg(p.pid, signal.SIGKILL), p.wait()))
        waits = "your edits to devboard/x.ts in the live folder"
        for _ in range(600):                                                                 # said, then in flight
            if (self.flight() or {}).get("note") == "waits: " + waits:
                break
            time.sleep(0.1)
        self.assertEqual(self.flight()["note"], "waits: " + waits)
        self.assertIn(f"[tools]   the merge waits: {waits}\n", self.log())
        self.assertEqual(git(self.t, "log", "--format=%s", "-1", "main"), "start")           # nothing merged meanwhile


class Parked(Loop):
    def test_still_failing_after_its_fix_session_the_item_waits_for_the_maintainer_its_branch_kept(self):
        self.plan("broken devboard/y.ts", "noop")
        self.loop()
        work = self.main_work()
        queue, waiting = work.split("## Waiting for the maintainer")
        self.assertNotIn("First item", queue.split("## Queue")[1])
        self.assertIn("## Done", waiting)                                                    # made after the Queue
        self.assertIn("- **First item.** *(S · feature)* Parked by the tools runner on ", waiting)
        self.assertIn("devboard/check.sh failed (tests) after a fix session", " ".join(waiting.split()))
        self.assertIn("Its branch: tools/first-item", waiting)
        self.assertIn("The item: Build the first thing. More words.", " ".join(waiting.split()))
        self.assertEqual(git(self.t, "log", "--format=%s", "-1", "tools/first-item"), "The item")   # kept for a look
        self.assertEqual(git(self.t, "log", "--format=%s", "-1", "main"), "work.md: parked First item.")
        self.assertFalse(os.path.exists(self.wt))
        self.assertIsNone(self.flight())                                                     # nothing in flight
        self.assertIn('[tools]   parked "First item."', self.log())

    def test_a_session_that_asks_parks_its_item_with_its_words_and_no_empty_branch(self):
        self.plan("park the look is not settled: two mockups wait")
        self.loop()
        waiting = self.main_work().split("## Waiting for the maintainer")[1]
        self.assertIn("the build session says: the look is not settled: two mockups wait. Nothing was committed.", " ".join(waiting.split()))
        self.assertEqual(git(self.t, "branch", "--list", "tools/*"), "")

    def test_a_clash_with_main_parks_it(self):
        self.plan("moves devboard/z.ts devboard/z.ts")
        self.loop()
        self.assertIn("it clashes with main (devboard/z.ts): rebase it by hand", " ".join(self.main_work().split()))
        self.assertEqual(len(self.calls()), 1)                                               # no fix session for a clash

    def test_a_session_with_no_answer_parks_it_and_a_parked_branch_name_is_never_taken_again(self):
        git(self.t, "branch", "tools/first-item")                                           # a parked one keeps it
        self.plan("nothing")
        self.loop()
        self.assertIn("on branch tools/first-item-2", self.calls()[0]["argv"][1])
        self.assertIn("the build session did not finish (no result line)", " ".join(self.main_work().split()))


class Pass(Loop):
    def test_stop_tools_ends_the_loop_at_its_top(self):
        write(self.env["STOP_FILE"], "")
        self.loop()
        self.assertRegex(self.log(), r"\[tools\] started: .*\n.*\[tools\] stopped \(STOP-tools file\)\n$")

    def test_the_first_item_is_read_from_mains_work_md_a_wrapped_title_whole(self):
        write(os.path.join(self.t, "work.md"), "## Queue (in order)\n\n1. **A title that runs\n   onto its next line.** *(S · bug)* x\n")
        git(self.t, "commit", "-qam", "edit")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools] start: A title that runs onto its next line.\n", self.log())

    def test_work_md_is_groomed_and_committed_before_its_first_item_is_built(self):
        write(os.path.join(self.t, "work.md"), "## Queue (in order)\n\n1. **Big.** *(M · feature)* x\n2. **Small.** *(S · bug)* x\n")
        git(self.t, "commit", "-qam", "unsorted")
        self.plan("park not now")
        self.loop()
        self.assertEqual(git(self.t, "log", "--format=%s", "-2", "main").splitlines(),
                         ["work.md: parked Small.", "work.md: groomed by the runner (the queue rule)"])
        self.assertIn("[tools]   groomed the tools' queue: 2 → 1 Small.", self.log())
        self.assertIn("[tools] start: Small.", self.log())

    def test_a_queue_of_two_bullet_items_is_numbered_by_the_groom_and_its_first_one_built(self):
        write(os.path.join(self.t, "work.md"), "## Queue (in order)\n\n- **First bullet.** *(S · bug)* x\n  more.\n"
                                               "- **Second bullet.** *(S · bug)* y\n\n## Done\n")
        git(self.t, "commit", "-qam", "bullets")
        self.plan("park not now")
        self.loop()
        self.assertIn("[tools]   groomed the tools' queue: numbered (it was a bullet): First bullet.\n", self.log())
        self.assertIn("[tools]   groomed the tools' queue: numbered (it was a bullet): Second bullet.\n", self.log())
        self.assertIn("## Queue (in order)\n\n1. **First bullet.** *(S · bug)* x\n   more.\n2. **Second bullet.** *(S · bug)* y\n",
                      git(self.t, "show", "main~1:work.md"))                                # the groom's commit
        self.assertIn("[tools] start: First bullet.\n", self.log())
        self.assertNotIn("is empty", self.log())

    def test_a_queue_line_it_cannot_read_is_said_never_empty(self):
        write(os.path.join(self.t, "work.md"), "## Queue (in order)\n\n**No number.** *(S · bug)* x\n\n## Done\n")
        git(self.t, "commit", "-qam", "unreadable")
        self.loop(GATE_STOP=self.env["STOP_FILE"])
        self.assertIn("[tools] the tools' queue has a line it cannot read as an item (one begins \"1. **<title>**\"): "
                      "**No number.** *(S · bug)* x\n", self.log())
        self.assertIn("[tools] the tools' queue holds no item it can read: waiting for one\n", self.log())
        self.assertNotIn("is empty", self.log())

    def test_an_empty_queue_waits_said_once(self):
        write(os.path.join(self.t, "work.md"), "## Queue (in order)\n\n## Done\n")
        git(self.t, "commit", "-qam", "empty")
        self.loop(GATE_STOP=self.env["STOP_FILE"])
        self.assertIn("[tools] the tools' queue is empty: waiting for an item\n", self.log())
        self.assertTrue(os.path.exists(os.path.join(self.t, "state", ".tools-idle")))

    def test_no_node_is_said_and_nothing_runs(self):
        r = subprocess.run(["/bin/bash", "runner/tools-runner.sh", "loop"], cwd=self.t, env=dict(self.env, PATH=self.bare_path()),
                           capture_output=True, text=True, timeout=120)
        self.assertEqual(r.returncode, 1)
        self.assertIn("[tools] no node that runs TypeScript (22.18 or newer): loop did not run\n", self.log())
        self.assertEqual(self.calls() if os.path.exists(self.env["CALLS"]) else [], [])

    def test_anything_but_loop_says_what_it_does(self):
        r = subprocess.run(["/bin/bash", "runner/tools-runner.sh", "start"], cwd=self.t, env=self.env, capture_output=True, text=True)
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
                               r"Back\s+into the Queue by hand once settled\. The item: Text\.\n\n## Done")
        rc, again = self.run_tool("park", "First item.", "no answer", "tools/first-item", text=text)
        self.assertEqual(again.count("Parked by the tools runner"), 2)
        self.assertIn("## Queue (in order)\n\n## Waiting", again)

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

    def test_park_of_an_item_not_in_the_queue_changes_nothing(self):
        self.assertEqual(self.run_tool("park", "Not there", "x", "none"), (1, WORK))


if __name__ == "__main__":
    unittest.main()
