"""Stop and Start (runner/stop.sh, run-queue.sh stop-all now|after and start): Stop writes state/STOPPED and starts
its end in tmux pr-watch-stop; Stop now lets a push under way finish (the ship lock), then every loop ends and every
runner session with it, never a process that is not one of theirs; After the current items waits for each loop to end
by itself; what a build left uncommitted is kept on a branch; Start ends the stop and starts everything; while
stopping now no Claude session and no push starts; the tests job, the errors loop and the watchdog end by themselves.
The reader (board/progressstop.py) says it, and the runners' own stops are no alarm then. tmux is a fake that starts
nothing (test_toolsrunner.Home); the processes ended are the test's own.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest

from test_toolsrunner import Home, git, write

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "board"))
import progressstop  # noqa: E402

LOOPS = ["pr-watch-queue", "pr-watch-bugs", "pr-watch-tools-runner", "pr-watch-tests", "pr-watch-errors", "pr-watch-watchdog",
         "pr-watch-health"]


class Stop(Home):
    def state(self, name):
        return os.path.join(self.t, "state", name)

    def run_sh(self, *args):
        return subprocess.run(["/bin/bash", "./run-queue.sh", *args], cwd=self.t, env=self.env, capture_output=True, text=True)

    def queue_sh(self, call):
        return self.bash(call, "run-queue.sh")

    def stopped(self):
        with open(self.state("STOPPED")) as f:
            return f.read().splitlines()

    def killed(self):
        return [l.split(" -t ", 1)[1] for l in self.tmux().splitlines() if l.startswith("kill-session")]

    def spawn(self, call):
        """run-queue.sh's <call> in the background, in a process group of its own: ended with all it started."""
        p = subprocess.Popen(["/bin/bash", "-c", f'eval "$(sed \'/^case "${{1:-}}" in/,$d\' run-queue.sh)"; {call}', "./run-queue.sh"],
                             cwd=self.t, env=self.env, start_new_session=True)
        self.addCleanup(lambda: p.poll() is None and os.killpg(p.pid, signal.SIGKILL))
        return p

    def process(self, name, seconds=60):
        """A process of the test's own, named <name> in ps (a stand-in for a runner session, a push, someone else's),
        reaped as soon as it ends, as a runner's are (a zombie still answers kill -0)."""
        p = subprocess.Popen(["/bin/bash", "-c", f'exec -a "{name}" sleep {seconds}'])
        threading.Thread(target=p.wait, daemon=True).start()
        self.addCleanup(lambda: p.poll() is None and (p.kill(), p.wait()))
        return p

    def test_stop_now_writes_stopped_and_starts_its_end_in_its_own_tmux_session(self):
        r = self.run_sh("stop-all", "now")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertRegex(self.stopped()[0], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d now$")
        self.assertIn(f"new-session -d -s pr-watch-stop LANE= {self.t}/run-queue.sh stop-wait", self.tmux())
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP-") or n == "STOP"])
        self.assertIn("stop: Stop pressed (now)", self.log())

    def test_after_the_current_items_tells_each_runner_to_end_after_its_item(self):
        self.run_sh("stop-all", "after")
        self.assertTrue(self.stopped()[0].endswith(" after"))
        for name in ("STOP", "STOP-bugs", "STOP-tools"):
            self.assertTrue(os.path.exists(self.state(name)), name)

    def test_stop_all_needs_now_or_after(self):
        r = self.run_sh("stop-all")
        self.assertEqual(r.returncode, 2)
        self.assertFalse(os.path.exists(self.state("STOPPED")))

    def test_stop_now_lets_a_push_under_way_finish_then_ends_everything_and_only_the_runners_sessions(self):
        pusher = self.process("push", 2)                              # holds the ship lock: a push under way
        write(self.state(".ship.lock/pid"), f"{pusher.pid}\n")
        write(self.state(".restart-pr-watch-bugs"), "")
        build, mine, yours, later = (self.process(n) for n in ("claude -p build", "sleep-not-a-session", "claude", "claude -p review"))
        for n, p in (("1-build", build), ("2-other", mine), ("3-yours", yours), ("4-stale", later)):
            write(os.path.join(self.t, "sessions", f"{n}.txt.pid"), f"{p.pid}\n")
        stale = os.path.join(self.t, "sessions", "4-stale.txt.pid")   # written an hour before its pid ran this: a pid
        os.utime(stale, (time.time() - 3600, time.time() - 3600))     # used again, someone else's "claude -p"
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        began = time.time()
        r = self.queue_sh("stop_wait")
        pusher.wait()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertGreater(time.time() - began, 1.5)                   # waited for the push
        lines = self.stopped()
        self.assertEqual(lines[1:3], ["waits: a push or release under way", "ending"])
        self.assertRegex(lines[3], r"^ended \d{4}-")
        self.assertEqual(self.killed(), ["pr-watch-restart"] + LOOPS)  # a restart first: it must start nothing again
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-bugs")))
        self.assertIsNotNone(build.poll())                             # the runner's session ended, not kept
        self.assertEqual([p.poll() for p in (mine, yours, later)], [None] * 3)   # anything else is never touched
        self.assertEqual([n for n in os.listdir(os.path.join(self.t, "sessions")) if n.endswith(".pid")], [])
        self.assertIn("stop: waits: a push or release under way", self.log())
        self.assertIn("stop: everything ended (stopped by you)", self.log())
        with open(self.state("tests-job.json")) as f:
            self.assertIn('"state": "off"', f.read())

    def test_after_the_current_items_waits_until_each_loop_ended_by_itself(self):
        write(self.env["TMUX_ALIVE"], "pr-watch-tests\npr-watch-errors\n")
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        end = self.spawn("stop_wait")
        time.sleep(1.5)
        self.assertEqual(self.stopped()[1:], ["waits: the tests job, the errors loop, on their items"])
        write(self.env["TMUX_ALIVE"], "")
        end.wait(timeout=15)
        self.assertRegex(self.stopped()[-1], r"^ended ")

    def test_what_a_build_left_uncommitted_is_kept_on_a_branch_and_its_folder_left_clean(self):
        dev = os.path.join(self.home, "Workspace", "pr-watch-dev")
        os.makedirs(dev)
        git(dev, "init", "-q", "-b", "item")
        write(os.path.join(dev, "a.txt"), "a\n")
        git(dev, "add", "-A")
        git(dev, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "first")
        write(os.path.join(dev, "a.txt"), "half done\n")
        write(os.path.join(dev, "new.txt"), "new\n")
        r = self.queue_sh(f'keep_work "{dev}"; keep_work "{self.t}"')
        self.assertEqual(r.returncode, 0, r.stderr)
        branch = git(dev, "branch", "--list", "stopped/*", "--format=%(refname:short)")
        self.assertRegex(branch, r"^stopped/pr-watch-dev-\d{8}-\d{6}$")
        self.assertEqual(git(dev, "show", f"{branch}:a.txt"), "half done")
        self.assertEqual(git(dev, "status", "--porcelain"), "")       # clean: the next build starts there
        self.assertEqual(git(dev, "log", "-1", "--format=%s", "item"), "first")   # the item's own branch as it was
        self.assertEqual(git(self.t, "branch", "--list", "stopped/*"), "")        # a clean folder: no branch
        self.assertIn(f"kept what pr-watch-dev had uncommitted: branch {branch}", self.log())

    def test_start_ends_the_stop_and_starts_everything(self):
        for name in ("STOPPED", "STOP", "STOP-bugs", "STOP-tools", "PAUSED"):
            write(self.state(name), "")
        r = self.run_sh("start")
        self.assertIn("started", r.stdout)
        self.assertEqual([n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith(("STOP", "PAUSED"))], [])
        self.assertEqual(self.killed(), ["pr-watch-stop"])             # its end, if it still ran, ends nothing more
        self.assertIn("stop: Start pressed: everything starts again", self.log())
        self.assertIn("new-session -d -s pr-watch-queue", self.tmux())

    def test_restart_does_nothing_while_stopped(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        write(self.env["TMUX_ALIVE"], "pr-watch-tools-runner\n")
        self.assertIn("stopped by you", self.run_sh("restart").stdout)
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-tools-runner")))

    def test_while_stopping_now_no_session_and_no_push_starts(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        waits = [self.spawn(call) for call in ("ready", "ship_lock")]
        time.sleep(1.5)
        self.assertEqual([p.poll() for p in waits], [None, None])        # both still wait
        self.assertFalse(os.path.exists(self.state(".ship.lock")))
        self.assertIn("Stop now pressed: no Claude session starts", self.log())
        self.assertNotIn("stopping", self.log())                         # the watchdog's word for a runner's own stop

    def test_while_stopping_now_a_push_under_way_may_start_the_session_it_needs(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        r = self.queue_sh('mv "$S/STOPPED" "$S/was"; ship_lock; mv "$S/was" "$S/STOPPED"; '   # took it before Stop now
                          'ready; echo "a rebase starts"; ship_unlock; echo "held: [$HELD]"')
        self.assertIn("a rebase starts", r.stdout)                       # its session starts, so the push can end
        self.assertIn("held: []", r.stdout)
        self.assertFalse(os.path.exists(self.state(".ship.lock")))

    def test_a_tools_merge_under_way_finishes_first(self):
        merging = self.process("tools-runner", 30)
        write(self.state(".tools-land.lock/pid"), f"{merging.pid}\n")
        self.assertEqual(self.queue_sh("under_way").stdout.strip(), "a tools merge under way")

    def test_a_stop_while_a_runner_waits_for_resume_ends_it_before_its_next_item(self):
        write(self.state("PAUSED"), "")
        write(self.state("STOP-tools"), "")
        r = self.bash('ready "$STOP"; echo "ready: $?"')                 # the tools runner's STOP
        self.assertIn("ready: 1", r.stdout)

    def test_stop_now_pushes_the_queue_items_a_killed_build_had_taken(self):
        write(self.state(".queue-base"), "abc1234\n")
        write(self.state(".queue-base-bugs"), "def5678\n")
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        r = self.queue_sh('save_queue() { echo "saved $1"; }; stop_wait')
        self.assertEqual([l for l in r.stdout.splitlines() if l.startswith("saved")], ["saved abc1234", "saved def5678"])
        self.assertFalse(os.path.exists(self.state(".queue-base")))

    def test_start_lets_an_end_that_runs_finish_first(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\nending\n")
        end = self.spawn('sleep 2; echo "ended 2026-10-07T18:03:00" >> "$S/STOPPED"')
        began = time.time()
        self.queue_sh("start_again")
        self.assertGreater(time.time() - began, 1.5)
        self.assertFalse(os.path.exists(self.state("STOPPED")))
        end.wait(timeout=5)

    def test_after_the_current_items_a_push_still_goes(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        r = self.queue_sh("ship_lock; cat state/.ship.lock/pid; ship_unlock")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertTrue(r.stdout.strip().isdigit())

    def test_the_tests_job_the_errors_loop_and_the_watchdog_end_by_themselves(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        self.assertEqual(self.queue_sh("tests_job").returncode, 0)
        self.assertEqual(self.queue_sh("errors_loop").returncode, 0)
        self.queue_sh("tools_watch")
        log = self.log()
        self.assertIn("tests: stopped by you", log)
        self.assertIn("errors: stopped by you", log)
        self.assertNotIn("new-session", self.tmux())                     # the watchdog starts nothing again

    def test_a_nap_ends_early_on_its_file(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        began = time.time()
        self.queue_sh('nap 600 "$S/STOPPED"')
        self.assertLess(time.time() - began, 5)


class Reader(unittest.TestCase):
    def setUp(self):
        self.path = os.path.join(tempfile.mkdtemp(), "STOPPED")
        self.addCleanup(lambda: os.path.exists(self.path) and os.remove(self.path))
        self.was, progressstop.paths.STOPPED = progressstop.paths.STOPPED, self.path
        self.addCleanup(lambda: setattr(progressstop.paths, "STOPPED", self.was))

    def test_nothing_stopped(self):
        self.assertIsNone(progressstop.stop())

    def test_how_since_what_it_waits_for_and_when_it_ended(self):
        write(self.path, "2026-10-07T18:02:11 after\nwaits: the tests job, on their items\n")
        st = progressstop.stop()
        self.assertEqual(st, {"how": "after", "since": "18:02", "waits": "the tests job, on their items", "ended": ""})
        self.assertEqual(progressstop.words(st), "Stopping after the current items (pressed at 18:02): waits for the tests job, on their items.")
        write(self.path, "2026-10-07T18:02:11 now\nwaits: a push or release under way\nended 2026-10-07T18:03:40\n")
        st = progressstop.stop()
        self.assertEqual(st, {"how": "now", "since": "18:02", "waits": "", "ended": "18:03"})
        self.assertTrue(progressstop.words(st).startswith("Stopped by you at 18:03: nothing runs"))

    def test_the_runners_own_stops_are_no_alarm(self):
        why = {"item": "", "why": "it ended with no word of its own", "said": "", "time": "18:03"}
        d = {"runner": {"running": False, "stopped": dict(why)}, "bugs": {"runner": {"state": "stopped", "stopped": dict(why)}},
             "tools": {"runner": {"state": "stopped", "stopped": dict(why)}}}
        progressstop.quiet(d)
        self.assertEqual([d["runner"]["stopped"], d["bugs"]["runner"]["state"], d["tools"]["runner"]["state"]], [None, "off", "off"])


if __name__ == "__main__":
    unittest.main()
