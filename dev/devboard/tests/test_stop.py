"""Stop and Start from run-queue.sh (stop-all now|after, stop-wait, start; runner/ts/stop.ts, the real world in
stopworld.mjs): Stop writes state/STOPPED and starts its end in tmux pr-watch-stop; Stop now lets a push or a tools merge
under way finish (their locks), then every loop ends and every runner session with it, never a process that is not one
of theirs; After the current items waits for each loop to end by itself; what a build left uncommitted is kept on a
branch; Start ends the stop and starts everything; while stopping now no Claude session and no push starts; the tests
job and the errors loop end by themselves. The parts on made-up worlds: runner/ts/tests/stop.test.mjs (the watchdog's
own end: watchdog.test.mjs). The board's reader says it (reader-stop.test.ts), and the runners' own stops are no alarm
then. tmux is a fake that starts nothing (test_toolsrunner.Home); the processes ended are the test's own.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import signal
import subprocess
import threading
import time
import unittest

from test_toolsrunner import Home, git, write


LOOPS = ["pr-watch-queue", "pr-watch-bugs", "pr-watch-testfix", "pr-watch-tools-runner", "pr-watch-tests", "pr-watch-errors", "pr-watch-watchdog",
         "pr-watch-health"]
SLOW = 60   # seconds a wait gets on a busy Mac: on 2026-10-15, at a load of 30, node took over 2 s to start


class Stop(Home):
    def state(self, name):
        return os.path.join(self.t, "state", name)

    def stopped(self):
        with open(self.state("STOPPED")) as f:
            return f.read().splitlines()

    def soon(self, check, what):
        """Waits until check() is true, up to SLOW seconds: a look every 0.1 s, never a fixed sleep."""
        for _ in range(SLOW * 10):
            if check():
                return
            time.sleep(0.1)
        self.fail(f"not within {SLOW} s: {what}")

    def killed(self):
        return [l.split(" -t ", 1)[1] for l in self.tmux().splitlines() if l.startswith("kill-session")]

    def spawn(self, *args, part=False):
        """run-queue.sh <args> (part: one of the runner's parts alone) in the background, in a process group of its own:
        ended with all it started."""
        call = ["/bin/bash", "-c", 'T="$PWD"; . runner/ts.sh; run_node "$@"', "part"] if part else ["/bin/bash", "./run-queue.sh"]
        p = subprocess.Popen([*call, *args], cwd=self.t, env=self.env, start_new_session=True)
        self.addCleanup(lambda: p.poll() is None and (os.killpg(p.pid, signal.SIGKILL), p.wait()))
        return p

    def process(self, name, seconds=60):
        """A process of the test's own, named <name> in ps (a stand-in for a runner session, a push, someone else's),
        reaped as soon as it ends, as a runner's are (a zombie still answers kill -0)."""
        p = subprocess.Popen(["/bin/bash", "-c", f'exec -a "{name}" sleep {seconds}'])
        threading.Thread(target=p.wait, daemon=True).start()
        self.addCleanup(lambda: p.poll() is None and (p.kill(), p.wait()))
        return p

    def test_stop_now_writes_stopped_and_starts_its_end_in_its_own_tmux_session(self):
        self.ok(self.run_queue("stop-all", "now"))
        self.assertRegex(self.stopped()[0], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d now$")
        self.assertIn(f"new-session -d -s pr-watch-stop LANE= {self.t}/run-queue.sh stop-wait", self.tmux())
        self.assertFalse([n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP-") or n == "STOP"])
        self.assertIn("stop: Stop pressed (now)", self.log())

    def test_after_the_current_items_tells_each_runner_to_end_after_its_item(self):
        self.ok(self.run_queue("stop-all", "after"))
        self.assertTrue(self.stopped()[0].endswith(" after"))
        for name in ("STOP", "STOP-bugs", "STOP-tools"):
            self.assertTrue(os.path.exists(self.state(name)), name)

    def test_stop_all_needs_now_or_after(self):
        self.assertEqual(self.run_queue("stop-all").returncode, 2)
        self.assertEqual(self.run_queue("stop-all", "soon").returncode, 2)
        self.assertFalse(os.path.exists(self.state("STOPPED")))

    def test_stop_now_lets_a_push_under_way_finish_then_ends_everything_and_only_the_runners_sessions(self):
        pusher = self.process("push")                                 # holds the ship lock: a push under way
        write(self.state(".ship.lock/pid"), f"{pusher.pid}\n")
        write(self.state(".restart-pr-watch-bugs"), "")
        write(self.state(".queue-base"), "abc1234\n")                   # pushed when it can be (stop.test.mjs), then gone
        build, mine, yours, later = (self.process(n) for n in ("claude -p build", "sleep-not-a-session", "claude", "claude -p review"))
        for n, p in (("1-build", build), ("2-other", mine), ("3-yours", yours), ("4-stale", later)):
            write(os.path.join(self.t, "sessions", f"{n}.txt.pid"), f"{p.pid}\n")
        stale = os.path.join(self.t, "sessions", "4-stale.txt.pid")   # written an hour before its pid ran this: a pid
        os.utime(stale, (time.time() - 3600, time.time() - 3600))     # used again, someone else's "claude -p"
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        end = self.spawn("stop-wait")
        self.soon(lambda: "waits: a push or release under way" in self.stopped(), "the wait for the push")
        self.assertIsNone(end.poll())                                  # waits for the push
        self.assertNotIn("ending", self.stopped())
        pusher.kill()                                                  # the push ends
        self.assertEqual(end.wait(timeout=SLOW), 0, self.log())
        lines = self.stopped()
        self.assertEqual(lines[1:3], ["waits: a push or release under way", "ending"])
        self.assertRegex(lines[3], r"^ended \d{4}-")
        self.assertEqual(self.killed(), ["pr-watch-restart"] + LOOPS)  # a restart first: it must start nothing again
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-bugs")))
        self.assertFalse(os.path.exists(self.state(".queue-base")))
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
        end = self.spawn("stop-wait")
        self.soon(lambda: self.stopped()[1:], "the wait for the loops")
        self.assertEqual(self.stopped()[1:], ["waits: the tests job, the errors loop, on their items"])
        write(self.env["TMUX_ALIVE"], "")
        self.assertEqual(end.wait(timeout=SLOW), 0, self.log())
        self.assertRegex(self.stopped()[-1], r"^ended ")

    def test_a_tools_merge_under_way_finishes_first(self):
        merging = self.process("tools-runner", 30)
        write(self.state(".tools-land.lock/pid"), f"{merging.pid}\n")
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        end = self.spawn("stop-wait")
        self.soon(lambda: self.stopped()[1:], "the wait for the merge")
        self.assertEqual(self.stopped()[1:], ["waits: a tools merge under way"])
        merging.kill()
        self.assertEqual(end.wait(timeout=SLOW), 0, self.log())
        self.assertRegex(self.stopped()[-1], r"^ended ")

    def test_what_a_build_left_uncommitted_is_kept_on_a_branch_and_its_folder_left_clean(self):
        dev = os.path.join(self.home, "Workspace", "pr-watch-work", "dev")
        clean = self.wt                                               # the tools runner's worktree, nothing changed
        for folder in (dev, clean):
            os.makedirs(folder)
            git(folder, "init", "-q", "-b", "item")
            write(os.path.join(folder, "a.txt"), "a\n")
            git(folder, "add", "-A")
            git(folder, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "first")
        write(os.path.join(dev, "a.txt"), "half done\n")
        write(os.path.join(dev, "new.txt"), "new\n")
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        self.ok(self.run_queue("stop-wait"))
        branch = git(dev, "branch", "--list", "stopped/*", "--format=%(refname:short)")
        self.assertRegex(branch, r"^stopped/dev-\d{8}-\d{6}$")
        self.assertEqual(git(dev, "show", f"{branch}:a.txt"), "half done")
        self.assertEqual(git(dev, "status", "--porcelain"), "")       # clean: the next build starts there
        self.assertEqual(git(dev, "log", "-1", "--format=%s", "item"), "first")   # the item's own branch as it was
        self.assertEqual(git(clean, "branch", "--list", "stopped/*"), "")         # a clean folder: no branch
        self.assertIn(f"kept what dev had uncommitted: branch {branch}", self.log())

    def test_start_ends_the_stop_and_keeps_every_pause(self):
        for name in ("STOPPED", "STOP", "STOP-bugs", "STOP-tools", "PAUSED", "PAUSED-bugs"):
            write(self.state(name), "")
        self.assertIn("started", self.ok(self.run_queue("start")).stdout)
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith(("STOP", "PAUSED"))),
                         ["PAUSED", "PAUSED-bugs"])                  # only Resume ends a Pause
        self.assertEqual(self.killed(), ["pr-watch-stop"])             # its end, if it still ran, ends nothing more
        self.assertIn("stop: Start pressed: everything starts again", self.log())
        self.assertIn("new-session -d -s pr-watch-queue", self.tmux())

    def test_start_lets_an_end_that_runs_finish_first(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\nending\n")
        end = subprocess.Popen(["/bin/bash", "-c", f'sleep 2; echo "ended 2026-10-07T18:03:00" >> "{self.state("STOPPED")}"'])
        self.addCleanup(lambda: end.poll() is None and (end.kill(), end.wait()))
        began = time.time()
        self.ok(self.run_queue("start"))
        self.assertGreater(time.time() - began, 1.5)
        self.assertFalse(os.path.exists(self.state("STOPPED")))
        end.wait(timeout=5)

    def test_restart_does_nothing_while_stopped(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        write(self.env["TMUX_ALIVE"], "pr-watch-tools-runner\n")
        self.assertIn("stopped by you", self.run_queue("restart").stdout)
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-tools-runner")))

    def test_while_stopping_now_no_session_and_no_push_starts(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        waits = [self.spawn("ready", part=True), self.spawn("push", "abc1234")]   # the push in node (push.ts)
        self.soon(lambda: "Stop now pressed: no Claude session starts" in self.log(), "the session's wait")
        self.assertEqual([p.poll() for p in waits], [None, None])        # both still wait
        self.assertFalse(os.path.exists(self.state(".ship.lock")))
        self.assertNotIn("stopping", self.log())                         # the watchdog's word for a runner's own stop

    def test_while_stopping_now_a_lock_held_before_may_start_the_session_it_needs(self):   # the push's own:
        lock = self.state(".ship.lock")                                                  # test_shipping.py
        self.ok(self.part("hold", lock, str(os.getpid())))                               # before Stop now
        write(self.state("STOPPED"), "2026-10-07T18:02:00 now\n")
        self.ok(self.part("ready", HELD=lock))                           # its session starts, so the push can end

    def test_after_the_current_items_a_push_still_goes(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        self.ok(self.part("hold", self.state(".ship.lock"), "4242"))
        with open(self.state(".ship.lock/pid")) as f:
            self.assertEqual(f.read(), "4242\n")

    def test_the_tests_job_and_the_errors_loop_end_by_themselves(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        self.ok(self.run_queue("tests"))
        self.ok(self.run_queue("errors"))
        log = self.log()
        self.assertIn("tests: stopped by you", log)
        self.assertIn("errors: stopped by you", log)
        self.assertNotIn("new-session", self.tmux())

    def test_a_nap_ends_early_on_its_file(self):
        write(self.state("STOPPED"), "2026-10-07T18:02:00 after\n")
        began = time.time()
        self.ok(self.part("nap", "600", self.state("STOPPED")))
        self.assertLess(time.time() - began, SLOW)


if __name__ == "__main__":
    unittest.main()
