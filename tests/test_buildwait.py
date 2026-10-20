"""PR Watch tells a build of any tool is running (bin/buildprocs.py, a table of each tool's processes) and a session
waits for one with bin/buildwait.py, which never counts itself or its caller. Errors / the maintainer, 2026-10-19: the
lock's heartbeat saw only Maven, and a session's own `while pgrep -f plexus.classworlds` loop matched its own shell and
waited 40 min for no build. No sandbox: the ps listing is given."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import buildprocs  # noqa: E402
import buildwait  # noqa: E402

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


class Heartbeat(unittest.TestCase):
    def test_a_gradle_build_makes_the_lock_heartbeat_longer(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("review_status_probe", os.path.join(REPO, "bin", "review-status.py"))
        source = open(spec.origin).read()
        self.assertTrue("buildprocs" in source, "the heartbeat reads the table, not Maven's names")
        self.assertNotIn("plexus", source.split("def heartbeat")[1].split("def lock_dismissed")[0])


if __name__ == "__main__":
    unittest.main()
