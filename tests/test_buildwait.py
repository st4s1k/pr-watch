"""PR Watch tells a build of any tool is running (bin/guard/buildprocs.py, a table of each tool's processes) and a session
waits for one with bin/buildwait.py, which never counts itself or its caller. Errors / the maintainer, 2026-10-19: the
lock's heartbeat saw only Maven, and a session's own `while pgrep -f plexus.classworlds` loop matched its own shell and
waited 40 min for no build. No sandbox: the ps listing is given."""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
from guard import buildprocs  # noqa: E402
import buildwait  # noqa: E402
from guard import macwait  # noqa: E402

ME = os.getpid()
GRADLE = "/usr/bin/java -Xmx64m -cp gradle-launcher-8.5.jar org.gradle.launcher.daemon.bootstrap.GradleDaemon 8.5"
MAVEN = "/usr/bin/java -classpath boot/plexus-classworlds-2.7.jar org.codehaus.plexus.classworlds.launcher.Launcher test"


def listing(*rows):
    """A ps listing, `pid ppid command` per row."""
    return "\n".join(f"{pid} {ppid} {command}" for pid, ppid, command in rows) + "\n"


class Table(unittest.TestCase):
    def test_each_tool_of_the_table_is_seen(self):
        for command in (MAVEN, GRADLE, "npm test", "/opt/bin/yarn run build", "pnpm test", "go test ./...",
                        "cargo build --release", "/usr/bin/python3 -m pytest tests", "pytest -q", "tox -e py311",
                        "node /usr/lib/node_modules/npm/bin/npm-cli.js test",
                        "/usr/bin/python3 -m unittest test_x.Class.test_y", "python3.12 -m unittest discover",
                        "/bin/bash /w/pr-watch/tests/run.sh test_sessions", "tests/run.sh",
                        "/usr/bin/python3 /w/pr-watch/tests/parallel.py test_a test_b"):
            with self.subTest(command=command):
                self.assertTrue(buildprocs.is_build(command))

    def test_a_command_that_only_names_a_build_is_not_one(self):
        for command in ("bash -c while pgrep -f plexus.classworlds; do sleep 5; done", "grep gradle notes.txt",
                        "vim pom.xml", "git commit -m go test fixed", "npm --version", "python3 buildwait.py",
                        "grep unittest notes.txt", "grep tests/run.sh WORK.md", "vim tests/parallel.py",
                        "python3 -m unittest_helper"):
            with self.subTest(command=command):
                self.assertFalse(buildprocs.is_build(command))


class Running(unittest.TestCase):
    def test_a_build_of_another_process_is_found(self):
        self.assertEqual(buildprocs.running(listing((4711, 1, GRADLE), (4712, 1, "vim x"))), [(4711, GRADLE)])

    def test_the_process_itself_and_its_callers_are_never_a_build(self):
        rows = listing((ME, 700, "python3 buildwait.py"), (700, 701, "bash -c npm test && buildwait.py"),
                       (701, 1, "pytest -q"), (900, 1, "cargo test"))
        self.assertEqual(buildprocs.running(rows, me=ME), [(900, "cargo test")])

    def test_nothing_running_is_an_empty_list(self):
        self.assertEqual(buildprocs.running(listing((1, 0, "launchd"))), [])

    def test_the_zsh_of_a_call_that_names_a_build_is_not_one(self):
        """2026-10-23: a Bash call's zsh held `pgrep -fl plexus.classworlds.launcher.Launcher` and was taken for a build."""
        zsh = "/bin/zsh -c edit && buildwait.py && pgrep -fl plexus.classworlds.launcher.Launcher"
        self.assertEqual(buildprocs.running(listing((ME, 85618, "python3 buildwait.py"), (85618, 1, zsh)), me=ME), [])


class Wait(unittest.TestCase):
    def wait(self, listings, limit=100, poll=10):
        clock = {"now": 0}
        feed = iter(listings)

        def sleep(seconds):
            clock["now"] += seconds
        with mock.patch.object(buildwait, "listing", side_effect=lambda: next(feed)):
            return buildwait.wait(limit=limit, poll=poll, sleep=sleep, now=lambda: clock["now"], me=ME,
                                  load=lambda: 0.5, cores=8), clock["now"]

    def test_it_returns_at_once_when_only_its_own_caller_names_a_build(self):
        caller = listing((ME, 700, "python3 buildwait.py"), (700, 1, "bash -c while pgrep -f plexus.classworlds; do :; done"))
        self.assertEqual(self.wait([caller]), ((True, "no build running"), 0))

    def test_it_waits_until_the_build_ends(self):
        busy, free = listing((4711, 1, GRADLE)), listing((1, 0, "launchd"))
        self.assertEqual(self.wait([busy, busy, free]), ((True, "no build running"), 20))

    def test_it_gives_up_after_the_limit_with_a_clear_line(self):
        busy = listing((4711, 1, GRADLE))
        (ok, said), _ = self.wait([busy] * 20, limit=30)
        self.assertFalse(ok)
        self.assertTrue(said.startswith("a build still runs after 30 s"), said)
        self.assertIn("4711", said)


class Says(unittest.TestCase):
    def wait(self, listings, limit=100, loads=None):
        clock = {"now": 0}
        feed, said = iter(listings), []
        feed_load = iter(loads or [0.5] * 50)

        def sleep(seconds):
            clock["now"] += seconds
        with mock.patch.object(buildwait, "listing", side_effect=lambda: next(feed)):
            buildwait.wait(limit=limit, poll=10, sleep=sleep, now=lambda: clock["now"], me=ME,
                           load=lambda: next(feed_load), cores=8, say=said.append)
        return said

    def test_the_limit_is_under_a_bash_calls_600_seconds(self):
        self.assertLess(buildwait.LIMIT, 600)

    def test_it_says_the_build_once_while_the_same_build_runs(self):
        busy, free = listing((4242, 1, MAVEN)), listing((1, 0, "launchd"))
        said = self.wait([busy, busy, busy, free])
        self.assertEqual(said, [f"waits for: 4242 {MAVEN[:60]}"])

    def test_it_says_again_when_the_holder_changes(self):
        said = self.wait([listing((4242, 1, MAVEN)), listing((4243, 1, GRADLE)), listing((1, 0, "launchd"))])
        self.assertEqual([line.split()[2] for line in said], ["4242", "4243"])

    def test_it_says_a_busy_mac_with_the_load(self):
        said = self.wait([listing((1, 0, "launchd"))] * 3, loads=[41.0, 41.0, 1.0])
        self.assertEqual(said, ["waits for: the Mac is busy: load 41"])

    def test_it_says_nothing_when_nothing_holds_it(self):
        self.assertEqual(self.wait([listing((1, 0, "launchd"))]), [])


class Load(unittest.TestCase):
    def wait(self, loads, cores=8, limit=100):
        clock = {"now": 0}
        feed = iter(loads)

        def sleep(seconds):
            clock["now"] += seconds
        with mock.patch.object(buildwait, "listing", return_value=listing((1, 0, "launchd"))):
            return buildwait.wait(limit=limit, poll=10, sleep=sleep, now=lambda: clock["now"], me=ME,
                                  load=lambda: next(feed), cores=cores), clock["now"]

    def test_a_load_above_twice_the_cores_waits_and_says_so(self):
        (ok, said), _ = self.wait([151.0] * 20, limit=30)
        self.assertFalse(ok)
        self.assertIn("the Mac is busy: load 151", said)

    def test_it_waits_until_the_load_drops(self):
        self.assertEqual(self.wait([151.0, 40.0, 3.0]), ((True, "no build running"), 20))

    def test_a_load_at_the_limit_or_below_does_not_wait(self):
        self.assertEqual(self.wait([16.0]), ((True, "no build running"), 0))


class Sleep(unittest.TestCase):
    def test_the_limit_counts_the_time_the_mac_slept(self):
        """2026-10-21: time.monotonic stood still for 43 min of sleep, and a 60 min wait counted 19."""
        asleep = time.clock_gettime(time.CLOCK_MONOTONIC) - time.monotonic()
        self.assertGreaterEqual(asleep, 0)
        wall = [0.0]

        def sleep(seconds):
            wall[0] += seconds + (2400 if wall[0] == 10 else 0)       # the Mac sleeps 40 min in the second poll
        with mock.patch.object(buildwait, "listing", return_value=listing((4711, 1, GRADLE))), \
                mock.patch.object(buildwait.time, "clock_gettime", side_effect=lambda which: wall[0]):
            (ok, said) = buildwait.wait(limit=1200, poll=10, sleep=sleep, me=ME, load=lambda: 0.5, cores=8)
        self.assertFalse(ok)
        self.assertLess(wall[0], 2500)
        self.assertTrue(said.startswith("a build still runs after 1200 s"), said)


class Marks(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-macwait-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.folder = "/w/tickets/API-4817/fix"

    def test_the_mark_is_there_while_it_waits_and_gone_after_the_block(self):
        with macwait.waiting(self.state, os.getpid(), self.folder):
            marks = macwait.live(self.state)
            self.assertEqual([(m["pid"], m["folder"], m["key"]) for m in marks], [(os.getpid(), self.folder, "API-4817")])
            self.assertTrue(marks[0]["since"])
        self.assertEqual(macwait.live(self.state), [])
        self.assertFalse(os.path.exists(macwait.path(self.state, os.getpid())))

    def test_the_mark_is_gone_after_an_error_in_the_block(self):
        with self.assertRaises(RuntimeError):
            with macwait.waiting(self.state, os.getpid(), self.folder):
                raise RuntimeError
        self.assertEqual(macwait.live(self.state), [])

    def test_a_folder_that_names_no_ticket_has_no_key(self):
        macwait.leave(self.state, os.getpid(), "/w/pr-watch")
        self.assertIsNone(macwait.live(self.state)[0]["key"])

    def test_a_dead_pids_mark_is_not_listed(self):
        dead = subprocess.Popen(["/usr/bin/true"])
        dead.wait()
        macwait.leave(self.state, dead.pid, self.folder)
        self.assertEqual(macwait.live(self.state), [])

    def test_a_term_signal_removes_the_mark(self):
        code = ("import sys, time; sys.path.insert(0, sys.argv[1]); from guard import macwait; "
                "ctx = macwait.waiting(sys.argv[2], __import__('os').getpid(), sys.argv[3]); ctx.__enter__(); "
                "print('up', flush=True); time.sleep(60)")
        child = subprocess.Popen([sys.executable, "-c", code, os.path.join(REPO, "bin"), self.state, self.folder],
                                 stdout=subprocess.PIPE, text=True)
        self.addCleanup(child.kill)
        self.assertEqual(child.stdout.readline().strip(), "up")
        self.assertEqual([m["pid"] for m in macwait.live(self.state)], [child.pid])
        child.send_signal(signal.SIGTERM)
        child.wait(timeout=10)
        self.assertEqual(macwait.live(self.state), [])

    def test_a_line_names_the_ticket_the_time_and_the_pid(self):
        text = macwait.line({"pid": 75681, "since": "2026-10-21T13:17:24Z", "folder": self.folder, "key": "API-4817"})
        self.assertRegex(text, r"^API-4817 waits for the Mac since \d\d:\d\d \(pid 75681\)$")


class HeldRuns(unittest.TestCase):
    RUN = (os.getppid(), 1, "/bin/bash tests/run.sh test_x")           # a live pid, as a run's is

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-machold-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def wait(self):
        feed = listing(self.RUN)
        with mock.patch.object(buildwait, "listing", side_effect=lambda: feed):
            return buildwait.wait(limit=0, poll=1, sleep=lambda s: None, now=lambda: 0, me=ME, load=lambda: 0.5,
                                  cores=8, state_dir=self.state)

    def test_a_run_that_holds_for_a_ticket_session_is_no_build(self):
        macwait.mark_hold(self.state, self.RUN[0])
        self.assertEqual(self.wait(), (True, "no build running"))

    def test_the_same_run_without_a_mark_still_counts(self):
        done, line = self.wait()
        self.assertFalse(done)
        self.assertIn(str(self.RUN[0]), line)

    def test_the_mark_of_a_dead_pid_counts_as_none(self):
        child = subprocess.Popen(["true"])
        child.wait()
        macwait.mark_hold(self.state, child.pid)
        self.assertEqual(macwait.holding(self.state), [])

    def test_hold_leaves_its_runs_mark_while_it_waits_and_removes_it_after(self):
        macwait.leave(self.state, os.getpid(), "/w/tickets/API-4817/fix")
        seen = []

        def sleep(seconds):
            seen.append(macwait.holding(self.state))
            macwait.remove(self.state, os.getpid())
        macwait.hold(self.state, say=lambda text: None, sleep=sleep, now=lambda: 0)
        self.assertEqual(seen, [[os.getppid()]])
        self.assertEqual(macwait.holding(self.state), [])


class Hold(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-macwait-")
        self.addCleanup(shutil.rmtree, self.state, True)
        macwait.leave(self.state, os.getpid(), "/w/tickets/API-4817/fix")

    def hold(self, free_after=None):
        clock, said = {"now": 0}, []

        def sleep(seconds):
            clock["now"] += seconds
            if free_after is not None and clock["now"] >= free_after:
                macwait.remove(self.state, os.getpid())
        done = macwait.hold(self.state, say=said.append, sleep=sleep, now=lambda: clock["now"])
        return done, said, clock["now"]

    def test_a_run_holds_while_a_mark_is_live_and_starts_when_it_goes(self):
        done, said, spent = self.hold(free_after=50)
        self.assertEqual((done, spent), (True, 50))
        self.assertEqual(said, ["waiting: a ticket session waits for the Mac (API-4817)"])

    def test_a_run_holds_at_most_twenty_minutes(self):
        done, said, spent = self.hold()
        self.assertEqual((done, spent, len(said)), (False, 1200, 1))

    def test_no_mark_means_no_wait_and_no_word(self):
        macwait.remove(self.state, os.getpid())
        self.assertEqual(self.hold(), (True, [], 0))


class Ctl(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="pr-watch-macwait-home-")
        self.addCleanup(shutil.rmtree, self.home, True)
        self.state = os.path.join(self.home, "state")
        os.makedirs(self.state)
        config = os.path.join(self.state, "config.json")      # the state folder is the config's own (core/home.py)
        with open(config, "w") as out:
            json.dump({"state_dir": self.state, "repos": []}, out)
        self.env = dict(os.environ, HOME=self.home, PR_WATCH_CONFIG=config, PYTHONDONTWRITEBYTECODE="1")

    def ctl(self, *args):
        return subprocess.run([os.path.join(BIN, "pr-watch-ctl.sh"), *args], env=self.env, capture_output=True, text=True, timeout=60)

    def test_mac_waits_prints_one_line_per_live_mark_and_nothing_when_none(self):
        self.assertEqual(self.ctl("mac-waits").stdout, "")
        macwait.leave(self.state, os.getpid(), "/w/tickets/API-4817/fix")
        said = self.ctl("mac-waits").stdout.splitlines()
        self.assertEqual(len(said), 1)
        self.assertRegex(said[0], rf"^API-4817 waits for the Mac since \d\d:\d\d \(pid {os.getpid()}\)$")
        self.assertEqual([m["key"] for m in json.loads(self.ctl("mac-waits", "--json").stdout)], ["API-4817"])

    def test_the_test_runner_holds_for_the_sandboxs_marks_not_the_real_ones(self):
        run = open(os.path.join(REPO, "tests", "run.sh")).read()
        self.assertLess(run.index("macwait.py hold"), run.index('echo "== safety"'))


class Heartbeat(unittest.TestCase):
    def test_a_gradle_build_makes_the_lock_heartbeat_longer(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("review_status_probe", os.path.join(REPO, "bin", "review-status.py"))
        source = open(spec.origin).read()
        self.assertTrue("buildprocs" in source, "the heartbeat reads the table, not Maven's names")
        self.assertNotIn("plexus", source.split("def heartbeat")[1].split("def lock_dismissed")[0])


if __name__ == "__main__":
    unittest.main()
