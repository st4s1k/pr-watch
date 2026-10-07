"""run-queue.sh with three runners: start starts the tools runner beside the others, stop and stop-tools stop it after
its item, restart stops each runner that runs after its item and restart-wait starts each again as soon as it ended
(never one that did not run, never twice), the watchdog starts a tools runner that ended with no word of its own and
leaves one that stopped with a reason, and its doctor never reads the tools runner's lines. tmux is a fake that starts
nothing (test_toolsrunner.Home): the sessions it calls alive are listed in a file.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import time
import unittest

from test_toolsrunner import Home, write


class Runners(Home):
    def queue_sh(self, call):
        return self.bash(call, "run-queue.sh")

    def state(self, name):
        return os.path.join(self.t, "state", name)

    def started(self):
        return [l.split(" -s ", 1)[1] for l in self.tmux().splitlines() if l.startswith("new-session")]

    def run_sh(self, *args):
        return subprocess.run(["/bin/bash", "./run-queue.sh", *args], cwd=self.t, env=self.env, capture_output=True, text=True)

    def test_start_starts_the_tools_runner_beside_the_others(self):
        write(self.state("STOP-tools"), "")
        self.assertIn("started", self.run_sh("start").stdout)
        names = [s.split()[0] for s in self.started()]
        self.assertEqual(names, ["pr-watch-watchdog", "pr-watch-health", "pr-watch-errors", "pr-watch-tests", "pr-watch-bugs",
                                 "pr-watch-tools-runner", "pr-watch-queue"])
        tools = next(s for s in self.started() if s.startswith("pr-watch-tools-runner"))
        self.assertEqual(tools, f"pr-watch-tools-runner LANE=tools nice -n 10 caffeinate -i {self.t}/runner/tools-runner.sh loop")
        self.assertFalse(os.path.exists(self.state("STOP-tools")))

    def test_stop_stops_the_three_and_stop_tools_the_tools_runner_alone(self):
        self.run_sh("stop-tools")
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP")), ["STOP-tools"])
        self.run_sh("stop")
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP")), ["STOP", "STOP-bugs", "STOP-tools"])

    def test_restart_stops_each_runner_that_runs_and_leaves_one_that_does_not(self):
        self.assertIn("no runner runs", self.run_sh("restart").stdout)
        self.assertEqual(self.started(), [])
        write(self.env["TMUX_ALIVE"], "pr-watch-bugs\npr-watch-tools-runner\n")
        self.assertIn("restarts after its item: pr-watch-bugs pr-watch-tools-runner", self.run_sh("restart").stdout)
        for name in ("STOP-bugs", "STOP-tools", ".restart-pr-watch-bugs", ".restart-pr-watch-tools-runner", ".restarting"):
            self.assertTrue(os.path.exists(self.state(name)), name)
        self.assertFalse(os.path.exists(self.state("STOP")))                                   # the feature runner: not running
        self.assertEqual(self.started(), [f"pr-watch-restart LANE= {self.t}/run-queue.sh restart-wait"])   # it never waits here

    def test_restart_wait_starts_each_runner_again_once_it_ended_then_the_watchdog(self):
        for name in (".restart-pr-watch-queue", ".restart-pr-watch-tools-runner", ".restarting", "STOP-tools"):
            write(self.state(name), "")
        r = self.queue_sh("restart_wait")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-queue", "pr-watch-tools-runner", "pr-watch-watchdog"])
        self.assertEqual([n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith((".restart", "STOP"))], [])
        self.assertIn("kill-session -t pr-watch-watchdog", self.tmux())                       # the watchdog on the new script too

    def test_a_watchdog_whose_doctor_works_is_left_to_it(self):
        doctor = subprocess.Popen(["/bin/bash", "-c", f'exec -a "{self.t}/runner/live.py x/1-doctor.txt doctor" sleep 30'])
        try:
            time.sleep(0.3)
            self.queue_sh("restart_wait")
        finally:
            doctor.kill()
        self.assertNotIn("kill-session", self.tmux())

    def test_restart_wait_lets_be_a_runner_that_runs_on_without_its_stop_file(self):
        write(self.env["TMUX_ALIVE"], "pr-watch-tools-runner\n")
        write(self.state(".restart-pr-watch-tools-runner"), "")                               # started meanwhile, by hand
        began = time.time()
        self.queue_sh("restart_wait")
        self.assertGreater(time.time() - began, 2.5)                                          # looked twice: once may be the old one
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-watchdog"])
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-tools-runner")))


class Watchdog(Home):
    def say(self, *lines):
        write(os.path.join(self.t, "state", "queue.log"), "".join(f"2026-10-07 01:0{i} {l}\n" for i, l in enumerate(lines)))

    def watch(self):
        return self.bash("tools_watch", "run-queue.sh")

    def starts(self):
        return [l for l in self.tmux().splitlines() if l.startswith("new-session -d -s pr-watch-tools-runner")]

    def test_a_tools_runner_gone_with_no_word_is_started_again_once(self):
        self.say("[tools] started: work.md's queue, one item at a time", "[tools] start: First item.", "  build session: READY x")
        self.watch()
        self.assertEqual(len(self.starts()), 1)
        self.assertIn("watchdog: the tools runner stopped with no word of its own (last: start: First item.): starting it again",
                      self.log())
        self.watch()                                                                          # the same last line: seen
        self.assertEqual(len(self.starts()), 1)

    def test_a_stop_of_its_own_a_running_one_or_a_restart_is_left_as_it_is(self):
        for last in ("[tools] stopped (STOP-tools file)", "[tools] stopping: no worktree at x", '[tools] no progress on "x" twice: stopping'):
            self.say("[tools] start: x", last)
            self.watch()
        self.say("[tools] start: y")
        write(self.env["TMUX_ALIVE"], "pr-watch-tools-runner\n")
        self.watch()
        write(self.env["TMUX_ALIVE"], "")
        write(os.path.join(self.t, "state", ".restart-pr-watch-tools-runner"), "")
        self.watch()
        self.assertEqual(self.starts(), [])

    def test_a_fourth_stop_in_12_hours_is_left_for_the_maintainer(self):
        now = int(time.time())
        write(os.path.join(self.t, "state", ".watchdog-tools-tries"), f"{now - 60}\n{now - 30}\n{now - 10}\n")
        self.say("[tools] start: x")
        self.watch()
        self.assertEqual(self.starts(), [])
        self.assertIn("watchdog: the tools runner stopped a 4th time in 12 h: left for the maintainer",
                      self.log())

    def test_the_runners_doctor_never_reads_the_tools_runners_lines(self):
        self.say("stopping: the build session did not finish", "[tools] stopped (STOP-tools file)", "[tools] stopping: x")
        self.assertEqual(self.bash("last_stop", "run-queue.sh").stdout.strip(), "1:2026-10-07 01:00 stopping: the build session did not finish")


if __name__ == "__main__":
    unittest.main()
