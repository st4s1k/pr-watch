"""run-queue.sh with four runners (runner/ts/control.ts and restart.ts, the real world in controlworld.mjs): start
starts the tools runner beside the others, stop and stop-tools stop it after its item, restart stops each runner that
runs after its item and restart-wait starts each again as soon as it ended (never one that did not run, never twice),
then the watchdog, unless its doctor works; the watchdog starts a tools runner it saw running that ended with no word
of its own (the part watch-look, its look once) and leaves one the maintainer stopped. The watchdog's doctors on a
made-up world: runner/ts/tests/watchdog.test.mjs. tmux is a fake that starts nothing (test_toolsrunner.Home): the
sessions it calls alive are listed in a file.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import subprocess
import time
import unittest

from test_toolsrunner import Home, write


class Runners(Home):
    def state(self, name):
        return os.path.join(self.t, "state", name)

    def started(self):
        return [l.split(" -s ", 1)[1] for l in self.tmux().splitlines() if l.startswith("new-session")]

    def test_start_starts_the_tools_runner_beside_the_others(self):
        write(self.state("STOP-tools"), "")
        self.assertIn("started", self.run_queue("start").stdout)
        names = [s.split()[0] for s in self.started()]
        self.assertEqual(names, ["pr-watch-watchdog", "pr-watch-health", "pr-watch-errors", "pr-watch-tests", "pr-watch-bugs",
                                 "pr-watch-testfix", "pr-watch-tools-runner", "pr-watch-queue"])
        tools = next(s for s in self.started() if s.startswith("pr-watch-tools-runner"))
        self.assertEqual(tools, f"pr-watch-tools-runner LANE=tools nice -n 10 caffeinate -i {self.t}/runner/tools-runner.sh loop")
        self.assertFalse(os.path.exists(self.state("STOP-tools")))

    def test_boot_at_login_starts_them_unless_you_stopped_them(self):
        write(self.state("STOPPED"), "2026-10-13T20:00:00 after\nended 2026-10-13T20:00:00\n")
        self.assertIn("stopped by you: nothing started", self.run_queue("boot").stdout)
        self.assertEqual(self.started(), [])
        self.assertTrue(os.path.exists(self.state("STOPPED")))                                 # Start ends it, never boot
        os.remove(self.state("STOPPED"))
        self.assertIn("started", self.run_queue("boot").stdout)
        self.assertEqual([s.split()[0] for s in self.started()][-1], "pr-watch-queue")

    def test_stop_stops_the_four_and_stop_tools_and_stop_testfix_one_runner_alone(self):
        self.run_queue("stop-tools")
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP")), ["STOP-tools"])
        self.run_queue("stop-testfix")
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP")), ["STOP-testfix", "STOP-tools"])
        self.run_queue("stop")
        self.assertEqual(sorted(n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith("STOP")),
                         ["STOP", "STOP-bugs", "STOP-testfix", "STOP-tools"])

    def test_restart_stops_each_runner_that_runs_and_leaves_one_that_does_not(self):
        write(self.env["TMUX_ALIVE"], "pr-watch-tests\n")
        self.assertIn("no runner runs", self.run_queue("restart").stdout)
        self.assertEqual(self.started(), [])
        write(self.env["TMUX_ALIVE"], "pr-watch-bugs\npr-watch-tools-runner\npr-watch-tests\n")
        self.assertIn("restarts after its item: pr-watch-bugs pr-watch-tools-runner", self.run_queue("restart").stdout)
        for name in ("STOP-bugs", "STOP-tools", ".restart-pr-watch-bugs", ".restart-pr-watch-tools-runner", ".restarting"):
            self.assertTrue(os.path.exists(self.state(name)), name)
        self.assertFalse(os.path.exists(self.state("STOP")))                                   # the feature runner: not running
        self.assertEqual(self.started(), [f"pr-watch-restart LANE= {self.t}/run-queue.sh restart-wait"])   # it never waits here

    def test_restart_wait_starts_each_runner_again_once_it_ended_then_the_watchdog(self):
        for name in (".restart-pr-watch-queue", ".restart-pr-watch-tools-runner", ".restarting", "STOP-tools"):
            write(self.state(name), "")
        write(self.env["TMUX_ALIVE"], "pr-watch-tests\n")
        self.ok(self.run_queue("restart-wait"))
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-queue", "pr-watch-tools-runner", "pr-watch-watchdog"])
        self.assertEqual([n for n in os.listdir(os.path.join(self.t, "state")) if n.startswith((".restart", "STOP"))], [])
        self.assertIn("kill-session -t pr-watch-watchdog", self.tmux())                       # the watchdog on the new script too

    def test_restart_starts_the_tests_job_when_it_is_gone_but_not_one_you_turned_off(self):
        self.assertIn("no runner runs", self.run_queue("restart").stdout)                      # nothing runs at all
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-tests"])
        write(self.env["TMUX_ALIVE"], "")
        write(self.state(".off-pr-watch-tests"), "")
        self.assertEqual(len(self.started()), 1)                                               # still the first one's line
        self.run_queue("restart")
        self.assertEqual(len(self.started()), 1)

    def test_start_tests_starts_the_tests_job_whatever_turned_it_off(self):
        write(self.state(".off-pr-watch-tests"), "")
        self.assertIn("the tests job runs", self.run_queue("start-tests").stdout)
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-tests"])
        self.assertFalse(os.path.exists(self.state(".off-pr-watch-tests")))

    def test_a_watchdog_whose_doctor_works_is_left_to_it(self):
        doctor = subprocess.Popen(["/bin/bash", "-c", f'exec -a "{self.t}/runner/live.py x/1-doctor.txt doctor" sleep 30'])
        try:
            time.sleep(0.3)
            self.ok(self.run_queue("restart-wait"))
        finally:
            doctor.kill()
            doctor.wait()
        self.assertNotIn("kill-session", self.tmux())

    def test_restart_wait_lets_be_a_runner_that_runs_on_without_its_stop_file(self):
        write(self.env["TMUX_ALIVE"], "pr-watch-tools-runner\npr-watch-tests\n")
        write(self.state(".restart-pr-watch-tools-runner"), "")                               # started meanwhile, by hand
        began = time.time()
        self.ok(self.run_queue("restart-wait"))
        self.assertGreater(time.time() - began, 2.5)                                          # looked twice: once may be the old one
        self.assertEqual([s.split()[0] for s in self.started()], ["pr-watch-watchdog"])
        self.assertFalse(os.path.exists(self.state(".restart-pr-watch-tools-runner")))



class Watchdog(Home):
    def say(self, *lines):
        write(os.path.join(self.t, "state", "queue.log"), "".join(f"2026-10-07 01:0{i} {l}\n" for i, l in enumerate(lines)))

    def up(self, *names):
        write(os.path.join(self.t, "state", ".watchdog-up"), "".join(n + "\n" for n in names))

    def watch(self):
        return self.ok(self.part("watch-look"))

    def starts(self):
        return [l for l in self.tmux().splitlines() if l.startswith("new-session -d -s pr-watch-tools-runner")]

    def test_a_tools_runner_gone_with_no_word_is_started_again_once(self):
        self.say("[tools] started: work.md's queue, one item at a time", "[tools] start: First item.", "  build session: READY x")
        self.up("pr-watch-tools-runner")
        self.watch()
        self.assertEqual(len(self.starts()), 1)
        self.assertIn("watchdog: the tools runner stopped with no word of its own (last: start: First item.): started it again",
                      self.log())
        self.watch()                                                                          # not seen running since
        self.assertEqual(len(self.starts()), 1)

    def test_the_maintainers_stop_a_running_one_or_a_restart_is_left_as_it_is(self):
        self.say("[tools] start: x", "[tools] stopped (STOP-tools file)")
        self.up("pr-watch-tools-runner")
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
        write(os.path.join(self.t, "state", ".watchdog-tries-tools"), f"{now - 60}\n{now - 30}\n{now - 10}\n")
        self.say("[tools] start: x")
        self.up("pr-watch-tools-runner")
        self.watch()
        self.assertEqual(self.starts(), [])
        self.assertIn("watchdog: the tools runner stopped with no word of its own (last: start: x): left for the maintainer "
                      "(the 4th in 12 h)", self.log())


if __name__ == "__main__":
    unittest.main()
