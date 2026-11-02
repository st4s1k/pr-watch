"""The test harness cleans up after itself: no temp folder is left once a test is done (tests/run.sh also fails
when one is). tests/run.sh runs the tests side by side (tests/parallel.py), and no test takes another's ports."""
import glob
import io
import json
import os
import plistlib
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import textwrap
import threading
import time
import unittest
import urllib.request
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import browser  # noqa: E402
import budget  # noqa: E402
import bytecode  # noqa: E402
from core.files import locked  # noqa: E402
import installs  # noqa: E402
import clone  # noqa: E402
import prwatch  # noqa: E402
import parallel  # noqa: E402
import repocopies  # noqa: E402
from readonly import ReadOnly  # noqa: E402
import sandbox  # noqa: E402
import slowest  # noqa: E402
from sandbox import GIT, Sandbox, alive  # noqa: E402


def counting(test):
    """A folder of counts of the test's own (tests/budget.py), as tests/run.sh gives a run: {kind: count} from it."""
    folder = tempfile.mkdtemp(prefix="pr-watch-counts-")
    test.addCleanup(shutil.rmtree, folder, True)
    patch = mock.patch.dict(os.environ, PR_WATCH_TEST_COUNTS=folder)
    patch.start()
    test.addCleanup(patch.stop)
    return lambda: budget.totals(folder)


def own_store(test):
    """A folder of install and repo templates of the test's own, not the run's (tests/installs.py store())."""
    store = tempfile.mkdtemp(prefix="pr-watch-installs-")
    test.addCleanup(shutil.rmtree, store, True)
    patch = mock.patch.object(installs, "_store", store)
    patch.start()
    test.addCleanup(patch.stop)


class Cleanup(unittest.TestCase):
    def test_close_stops_the_watcher_job_before_it_deletes_the_folder(self):
        """Item: sandbox HOMEs came back after the test, holding only Library/Caches/com.apple.python: a
        background Python child wrote its cache there after the folder was deleted."""
        box = Sandbox()
        self.addCleanup(box.close)
        result = box.run(["./install.sh", "--no-app", "--no-wait"])     # the fake launchd starts a watcher cycle
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        jobs = box.jobs()
        self.assertTrue(jobs, "the fake launchctl records the job it started")
        self.assertEqual(box.env.get("PYTHONDONTWRITEBYTECODE"), "1")
        box.close()
        self.assertFalse(os.path.exists(box.home))
        self.assertEqual([pid for pid in jobs if alive(pid)], [], "a job outlived the sandbox")
        self.assertFalse(os.path.exists(box.home), "something wrote into the sandbox after it was deleted")

    def test_close_stops_what_the_dashboard_started_in_a_session_of_its_own(self):
        """Item: a sandbox folder came back after test_pages: the dashboard's threadcarry.py run, in a session of its
        own, outlived the test and its clone wrote into the folder again."""
        box = Sandbox()
        self.addCleanup(box.close)
        clone = "import os, sys, time; time.sleep(30); os.makedirs(sys.argv[1])"   # writes the folder, much later
        later = ("import subprocess, sys, time; print(subprocess.Popen([sys.executable, '-c', *sys.argv[1:]], "
                 "start_new_session=True).pid, flush=True); time.sleep(60)")
        dashboard = subprocess.Popen([sys.executable, "-c", later, clone, os.path.join(box.home, "clones")],
                                     text=True, stdout=subprocess.PIPE, start_new_session=True)
        box.processes.append(dashboard)
        run = int(dashboard.stdout.readline())            # the dashboard's run, in a session of its own
        box.close()
        self.assertFalse(alive(run), "the dashboard's run outlived the sandbox and would write into it again")
        self.assertFalse(os.path.exists(box.home))

    def test_the_unit_tests_leave_nothing_in_the_temp_folder(self):
        """Item: one run of test_decisions left pr-watch-unit-* and tmp* folders in /tmp."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([sys.executable, "-W", "ignore::ResourceWarning", "-m", "unittest", "tests.test_decisions"],
                             cwd=REPO, env=dict(os.environ, TMPDIR=folder), capture_output=True, text=True, timeout=120)
        failed = re.findall(r"^(?:FAIL|ERROR): (\w+) \(tests\.test_decisions\.(\w+)", run.stderr, re.M)
        said = ", ".join(f"{klass}.{test}" for test, klass in failed) or "see below"   # the line the tests job quotes
        self.assertEqual(run.returncode, 0, f"failed: {said}\n{run.stderr[-2000:]}")
        self.assertEqual(os.listdir(folder), [])

    def test_an_interrupted_test_still_stops_its_server_and_deletes_its_sandbox(self):
        """Item: Ctrl-C during a run left a dashboard running per job, and sometimes the run's temp folder: an
        interrupted test's cleanups do not run, and the server went on writing into its sandbox."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        test = ("import sys, time; sys.path.insert(0, sys.argv[1]); from sandbox import Sandbox; box = Sandbox(); "
                "proc, _, _ = box.start_server(); print(proc.pid, flush=True); time.sleep(60)")
        for sig in (signal.SIGINT, signal.SIGTERM):
            with subprocess.Popen([sys.executable, "-c", test, TESTS], env=dict(os.environ, TMPDIR=folder),
                                  stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True) as proc:
                server = int(proc.stdout.readline())
                proc.send_signal(sig)
                proc.wait(timeout=30)
            if alive(server):                             # not left running for 15 minutes
                os.killpg(server, signal.SIGTERM)
                self.fail(f"the server outlived the test stopped by {sig.name}")
            self.assertEqual(os.listdir(folder), [], f"the sandbox outlived the test stopped by {sig.name}")


class Parallel(unittest.TestCase):
    class Leaves(unittest.TestCase):
        """A test that leaves a file in its temp folder, for the run below (a class in a class: no other run
        collects it)."""

        def test_leaves_a_file(self):
            with open(os.path.join(tempfile.gettempdir(), "left-behind"), "w"):
                pass

    class Notifies(unittest.TestCase):
        """A test with no notifier log and no system-notifier switch that notifies, as test_channelauto's failed join
        did, for the run below."""

        def test_notifies(self):
            if shutil.which("osascript") != os.path.join(TESTS, "noscreen", "osascript"):   # else on the screen
                self.skipTest("only in a job of tests/parallel.py, where tests/noscreen refuses osascript")
            state = tempfile.mkdtemp()
            self.addCleanup(shutil.rmtree, state, True)
            with mock.patch.dict(os.environ):
                os.environ.pop("PR_WATCH_NOTIFIER_LOG")
                os.environ.pop("PR_WATCH_NO_SYSTEM_NOTIFIER", None)
                prwatch.notify({"state_dir": state}, "api #199: a test notification")

    class Fixture(unittest.TestCase):
        """A class with a fixture shared by its tests, for the part sizes below."""

        @classmethod
        def setUpClass(cls):
            pass

        def test_nothing(self):
            pass

    def test_a_class_with_a_shared_fixture_gets_larger_parts(self):
        """The full suite: three tests job runs under 15 min. A setUpClass runs once per part (test_pages.Pages: an
        install copied, a dashboard started with the cards' read before it, a quiet stream waited for): 24 parts of 6
        became 12 of 12."""
        self.assertTrue(parallel.shared(self.Fixture("test_nothing")))
        self.assertFalse(parallel.shared(self.Leaves("test_leaves_a_file")))
        listed = subprocess.run([sys.executable, os.path.join(TESTS, "parallel.py"), "--list", "test_stream.Server",
                                 "test_harness.Ports"], capture_output=True, text=True, cwd=REPO)
        self.assertEqual(listed.returncode, 0, listed.stderr)
        self.assertEqual({line["class"]: line["shared"] for line in map(json.loads, listed.stdout.splitlines())},
                         {"tests.test_stream.Server": True, "tests.test_harness.Ports": False})
        tests = [{"id": f"tests.test_a.{name}.test_{n}", "class": f"tests.test_a.{name}", "shared": name == "Pages"}
                 for name in ("Pages", "Slow") for n in range(13)]
        self.assertEqual([(label, len(ids)) for label, ids in parallel.plan(tests, part=6, shared_part=12)], [
            ("test_a.Pages 1/2", 7), ("test_a.Pages 2/2", 6),
            ("test_a.Slow 1/3", 5), ("test_a.Slow 2/3", 4), ("test_a.Slow 3/3", 4)])

    def test_a_name_lists_its_tests(self):
        """Bug, v1.90.0 to v1.90.3: listing()'s loop bound "suite", so its names branch called that unset name in
        place of suite(): every run by name (a rerun of failed tests, a module run, run.sh --changed) died before any
        test. The name is this module's own class, so listing it here imports nothing new."""
        with mock.patch.object(sys, "path", list(sys.path)), mock.patch("sys.stdout", new_callable=io.StringIO) as out:
            parallel.listing(["test_harness.Parallel.Fixture"])
        self.assertEqual([json.loads(line) for line in out.getvalue().splitlines()],
                         [{"id": "tests.test_harness.Parallel.Fixture.test_nothing",
                           "class": "tests.test_harness.Parallel.Fixture", "shared": True}])

    def test_each_class_is_cut_into_parts_dealt_out_in_turn(self):
        listed = [{"id": f"tests.test_a.Slow.test_{n}", "class": "tests.test_a.Slow"} for n in range(7)]
        listed += [{"id": "tests.test_a.Fast.test_x", "class": "tests.test_a.Fast"},
                   {"id": "tests.test_nope", "class": "tests.test_nope"}]             # a name that did not load
        self.assertEqual(parallel.plan(listed, part=3), [
            ("test_a.Slow 1/3", ["tests.test_a.Slow.test_0", "tests.test_a.Slow.test_3", "tests.test_a.Slow.test_6"]),
            ("test_a.Slow 2/3", ["tests.test_a.Slow.test_1", "tests.test_a.Slow.test_4"]),
            ("test_a.Slow 3/3", ["tests.test_a.Slow.test_2", "tests.test_a.Slow.test_5"]),
            ("test_a.Fast", ["tests.test_a.Fast.test_x"]),
            ("test_nope", ["tests.test_nope"])])

    def test_the_last_lines_add_up_every_job_in_unittest_words(self):
        """Other scripts read "ALL CHECKS PASSED (Ran N tests in Xs OK )" from tests/run.sh: N over all jobs."""
        outputs = ["test_a ... ok\n" + "-" * 70 + "\nRan 3 tests in 1.000s\n\nOK\n",
                   "Ran 1 test in 0.100s\n\nOK (skipped=1)\n",
                   "Ran 2 tests in 2.000s\n\nFAILED (failures=1, skipped=2)\n",
                   "Fatal Python error: Segmentation fault\n"]                        # a job that died
        results = [parallel.counts(output) for output in outputs]
        self.assertEqual(results[3], (0, {"errors": 1}, False))
        self.assertEqual(parallel.total(results, 12.3456).splitlines()[-3:],
                         ["Ran 6 tests in 12.346s", "", "FAILED (failures=1, errors=1, skipped=3)"])
        self.assertEqual(parallel.total(results[:2], 1).splitlines()[-3:],
                         ["Ran 4 tests in 1.000s", "", "OK (skipped=1)"])

    def test_a_run_shows_each_job_whole_in_order_and_a_failed_one_at_the_end(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([sys.executable, os.path.join(TESTS, "parallel.py"), "test_decisions.Words", "test_nope"],
                             cwd=REPO, env=dict(os.environ, TMPDIR=folder, TEST_JOBS="2", PR_WATCH_TEST_COUNTS=""),
                             capture_output=True, text=True, timeout=120)   # its tests are not the run's
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"^\d+ jobs, 2 at a time\n")
        blocks = re.split(r"^(?=-- |== )", run.stdout, flags=re.M)[1:]
        heads = [block.splitlines()[0] for block in blocks]
        words = [head for head in heads if head.startswith("-- test_decisions.Words")]
        self.assertGreater(len(words), 1, "a class of more than a few tests is cut into parts")
        self.assertEqual([head.split(" · ")[0] for head in words],
                         [f"-- test_decisions.Words {n}/{len(words)}" for n in range(1, len(words) + 1)])
        ran = 0
        for block in blocks[:len(words)]:                 # each part whole: its own tests and nothing else
            count = int(re.search(r" · (\d+) tests? · ", block).group(1))
            self.assertEqual(len(re.findall(r"^test_\w+ \(tests\.test_decisions\.Words\)(?:\n.*)? \.\.\. ok$", block,
                                            flags=re.M)), count, block)
            ran += count
        self.assertEqual(heads[len(words)].split(" · ")[0], "-- test_nope")
        self.assertTrue(heads[len(words)].endswith("FAILED, its output is at the end"))
        self.assertEqual(heads[len(words) + 1], "== failed: test_nope · 1 test · " + heads[len(words)].split(" · ")[2])
        self.assertIn("   alone: tests/run.sh test_nope\n", blocks[len(words) + 1])
        self.assertIn("No module named 'tests.test_nope'", blocks[len(words) + 1])
        self.assertRegex(blocks[-1], rf"^== all {len(words) + 1} jobs\n-{{70}}\nRan {ran + 1} tests in \d+\.\d{{3}}s\n\n"
                                     r"FAILED \(errors=1\)\n$")
        self.assertEqual(os.listdir(folder), [], "each job's own temp folder is removed once it is empty")

    def test_a_job_has_a_home_of_its_own_in_its_temp_folder(self):
        """Item: in a full run a test saw the real home folder (test_update runs git with the job's HOME, so git read
        the real ~/.gitconfig)."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        probe = "import os, tempfile; print(tempfile.gettempdir(), os.environ['HOME'])"
        with mock.patch.object(tempfile, "tempdir", folder):
            job = parallel.isolated("01-probe", ["-c", probe], capture_output=True)
        tmp, home = job.stdout.split()
        self.assertRegex(tmp, "^" + re.escape(folder + "/01-probe-"))
        self.assertEqual(home, os.path.join(tmp, "home"))
        self.assertEqual(os.listdir(folder), [], "both are removed when the job left them empty")

    def test_a_file_a_job_leaves_fails_the_run_and_the_last_line_keeps_its_form(self):
        """Other scripts read the last line of tests/run.sh: "... CHECKS ... (Ran N tests in Xs OK )"."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([os.path.join(TESTS, "run.sh"), "test_harness.Parallel.Leaves"], cwd=REPO,
                             env=dict(os.environ, TMPDIR=folder), capture_output=True, text=True, timeout=120)
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"\nFAIL the tests left temp folders behind: "
                                     r"01-test_harness\.Parallel\.Leaves-\w+/left-behind\n")
        self.assertRegex(run.stdout.splitlines()[-1], r"^SOME CHECKS FAILED \(Ran 1 test in \d+\.\d{3}s OK \)$")
        self.assertEqual(os.listdir(folder), [], "tests/run.sh deletes its temp folder in any case")

    def test_a_test_that_would_show_a_notification_on_the_screen_fails_its_job(self):
        """Item: "PR watch · Error · channels: api #199 …" came on the maintainer's screen at the start of suite runs:
        test_channelauto set no notifier log, so notify() ran osascript (a click opened Script Editor)."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([sys.executable, os.path.join(TESTS, "parallel.py"), "test_harness.Parallel.Notifies"],
                             cwd=REPO, env=dict(os.environ, TMPDIR=folder, PR_WATCH_TEST_COUNTS=""),
                             capture_output=True, text=True, timeout=120)
        said = textwrap.indent(run.stdout + run.stderr, "    ")     # indented: its FAIL lines are not this run's
        self.assertEqual(run.returncode, 1, said)
        self.assertTrue("-- test_harness.Parallel.Notifies · 1 test · " in run.stdout, said)
        self.assertTrue(" · FAILED, its output is at the end" in run.stdout, said)
        self.assertTrue("\nFAIL: notifications (tests.test_harness.Parallel.Notifies)\n" in run.stdout,
                        "in unittest's words: the runner's failed-tests.py names it\n" + said)
        shown = re.findall(r"^AssertionError: a test would have shown a notification on the Mac's screen: (\S+) .*$",
                           run.stdout, flags=re.M)
        self.assertEqual(shown, ["terminal-notifier", "osascript"], said)
        self.assertTrue("api #199: a test notification" in run.stdout, said)
        self.assertEqual(os.listdir(folder), [], "the job's records are removed with its folder")

    def test_a_job_writes_its_notifications_to_a_log_of_its_own(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        probe = ("import os, shutil; log = os.environ['PR_WATCH_NOTIFIER_LOG']; open(log, 'a').write('{}\\n');"
                 " print(log, os.environ['PR_WATCH_NO_SYSTEM_NOTIFIER'], shutil.which('osascript'),"
                 " shutil.which('terminal-notifier'))")
        with mock.patch.object(tempfile, "tempdir", folder):
            job = parallel.isolated("01-probe", ["-c", probe], capture_output=True)
        log, system, osascript, notifier = job.stdout.split()
        self.assertRegex(log, "^" + re.escape(folder + "/01-probe-") + r"\w+/notifications\.log$")
        self.assertEqual((system, osascript, notifier), ("1", os.path.join(TESTS, "noscreen", "osascript"),
                                                         os.path.join(TESTS, "noscreen", "terminal-notifier")))
        self.assertEqual(job.returncode, 0, "finding them is no notification")
        self.assertEqual(os.listdir(folder), [], "the log goes with the job's folder")

    def test_a_module_run_alone_gets_a_notifier_log_of_its_own(self):
        """Run without tests/run.sh (python3 -m unittest tests.test_x), a module that imports tests/sandbox.py still
        notifies into a log."""
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        env = {key: value for key, value in os.environ.items()
               if key not in ("PR_WATCH_NOTIFIER_LOG", "PR_WATCH_NO_SYSTEM_NOTIFIER")}
        probe = ("import os, sys; sys.path.insert(0, 'tests'); import sandbox;"
                 " print(os.environ['PR_WATCH_NOTIFIER_LOG'], os.environ['PR_WATCH_NO_SYSTEM_NOTIFIER'])")
        alone = subprocess.run([sys.executable, "-c", probe], cwd=REPO, env=dict(env, TMPDIR=folder),
                               capture_output=True, text=True, timeout=60)
        self.assertEqual(alone.returncode, 0, alone.stderr)
        log, system = alone.stdout.split()
        self.assertRegex(log, "^" + re.escape(folder) + r"/pr-watch-notices-\w+/notifications\.log$")
        self.assertEqual(system, "1")
        self.assertEqual(os.listdir(folder), [], "removed when the module's process ends")

    def test_by_default_as_many_jobs_at_once_as_cpus_minus_one(self):
        with mock.patch("os.cpu_count", return_value=10):
            with mock.patch.dict(os.environ, {"TEST_JOBS": ""}):
                self.assertEqual([parallel.width(jobs) for jobs in (40, 9, 3, 0)], [9, 9, 3, 1])
            with mock.patch.dict(os.environ, {"TEST_JOBS": "1"}):
                self.assertEqual(parallel.width(40), 1)
            with mock.patch.dict(os.environ, {"TEST_JOBS": "16"}):
                self.assertEqual(parallel.width(40), 16)
        with mock.patch("os.cpu_count", return_value=1), mock.patch.dict(os.environ, {"TEST_JOBS": ""}):
            self.assertEqual(parallel.width(40), 1)


class Slowest(unittest.TestCase):
    """The full suite under 15 min, the fifth cut: a job times each of its tests and a run names its slowest
    (tests/slowest.py). Finding the test that waited 60 s for nothing took six runs by hand."""

    class Two(unittest.TestCase):
        """A quick test and a slow one, for the run below (a class in a class: no other run collects it)."""

        def test_quick(self):
            pass

        def test_slow(self):
            time.sleep(0.3)

    def test_a_job_writes_down_each_test_s_seconds_and_the_run_names_the_slowest_first(self):
        counts = tempfile.mkdtemp(prefix="pr-watch-counts-")
        self.addCleanup(shutil.rmtree, counts, True)
        folder = tempfile.mkdtemp(prefix="pr-watch-harness-")
        self.addCleanup(shutil.rmtree, folder, True)
        run = subprocess.run([sys.executable, os.path.join(TESTS, "parallel.py"), "test_harness.Slowest.Two"], cwd=REPO,
                             env=dict(os.environ, TMPDIR=folder, PR_WATCH_TEST_COUNTS=counts), capture_output=True,
                             text=True, timeout=120)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"\ntest_slow \(tests\.test_harness\.Slowest\.Two\) \.\.\. ok\n",
                         "the job's output in unittest's words, as -m unittest says it")
        [(slow, slow_test), (quick, quick_test)] = slowest.slowest(counts)
        self.assertEqual((slow_test, quick_test), ("tests.test_harness.Slowest.Two.test_slow",
                                                   "tests.test_harness.Slowest.Two.test_quick"))
        self.assertGreaterEqual(slow, 0.3)
        self.assertLess(quick, slow)
        report = subprocess.run([sys.executable, os.path.join(TESTS, "slowest.py"), "--report", counts],
                                capture_output=True, text=True, timeout=60)
        self.assertEqual(report.stdout.splitlines(), [
            "     the slowest tests:", f"     {slow:6.1f} s  test_harness.Slowest.Two.test_slow",
            f"     {quick:6.1f} s  test_harness.Slowest.Two.test_quick"])

    def test_the_report_keeps_the_slowest_of_every_job_and_skips_a_line_cut_short(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-counts-")
        self.addCleanup(shutil.rmtree, folder, True)
        for name, lines in (("1.times", "2.0 tests.a.A.test_x\n61.5 tests.a.A.test_wait\n"),
                            ("2.times", "7.25 tests.b.B.test_y\n3."), ("3.txt", "installs\n")):
            with open(os.path.join(folder, name), "w") as out:
                out.write(lines)
        self.assertEqual(slowest.slowest(folder, count=2), [(61.5, "tests.a.A.test_wait"), (7.25, "tests.b.B.test_y")])
        self.assertEqual(len(slowest.slowest(folder)), 3, "the cut-short line and the counts are not tests")
        self.assertEqual(slowest.slowest(os.path.join(folder, "none")), [])


class Ports(unittest.TestCase):
    """Item: a full run dropped a connection in test_port_and_token_are_reused while another suite ran. A stopped
    server frees its port, and another test's new server could take it before the restart."""

    def test_each_sandbox_has_ports_no_other_sandbox_takes(self):
        one, two = Sandbox(), Sandbox()
        self.addCleanup(one.close)
        self.addCleanup(two.close)
        ranges = [range(first, last + 1) for first, last in
                  (map(int, box.env["PR_WATCH_DASH_PORTS"].split("-")) for box in (one, two))]
        self.assertEqual([len(ports) for ports in ranges], [9, 9])
        self.assertFalse(set(ranges[0]) & set(ranges[1]))
        for ports in ranges:
            self.assertLess(ports[-1], 49152, "below the ports macOS picks by itself")
            other = socket.socket()                       # another sandbox, also in another process
            self.addCleanup(other.close)
            with self.assertRaises(OSError):
                other.bind(("127.0.0.1", ports[0] - 1))

    def test_a_block_with_a_port_in_use_is_not_handed_out(self):
        """Item: a dashboard an interrupted run left on a sandbox port made the next sandbox with that block fail."""
        guard = sandbox.port_block()                     # a block no other sandbox takes meanwhile ...
        first = guard.getsockname()[1]
        busy = socket.socket()                            # ... where something serves on one of the nine ports
        self.addCleanup(busy.close)
        busy.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        busy.bind(("127.0.0.1", first + 4))
        busy.listen()
        guard.close()
        with mock.patch.object(sandbox, "PORT_BLOCKS", range(first, 49152, 10)):
            other = sandbox.port_block()
        self.addCleanup(other.close)
        self.assertGreater(other.getsockname()[1], first)

    def test_a_server_takes_the_first_free_port_of_its_sandbox_and_gets_it_back(self):
        box, other = Sandbox(), Sandbox()
        self.addCleanup(box.close)
        self.addCleanup(other.close)
        first = int(box.env["PR_WATCH_DASH_PORTS"].split("-")[0])
        taken = socket.socket()                           # something else already serves on the first one
        self.addCleanup(taken.close)
        taken.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)     # an earlier test may have closed connections on it
        taken.bind(("127.0.0.1", first))
        taken.listen()
        proc, base, _ = box.start_server()
        self.assertEqual(int(base.rsplit(":", 1)[1]), first + 1)
        box.stop(proc)
        other.start_server()                              # another test's new server, right after the stop
        _, again, _ = box.start_server()
        self.assertEqual(again, base)
        installed = Sandbox()                             # without the range, as installed: any free port
        self.addCleanup(installed.close)
        _, base, _ = installed.start_server(env={"PR_WATCH_DASH_PORTS": ""})
        self.assertGreaterEqual(int(base.rsplit(":", 1)[1]), 49152)


class CardsFirst(unittest.TestCase):
    """start_server() makes the check's read of the cards first only when the server it starts has a config: the
    one that copy reads, not the sandbox's (test_app.Built's app server on its setup page failed "no config")."""

    def test_the_config_is_the_one_the_started_copy_reads(self):
        box = Sandbox()
        self.addCleanup(box.close)
        app = os.path.join(box.home, "Applications", "PR Watch.app", "Contents", "Resources", "pr-watch")
        # This code as an app's copy (core/installed.py app_of: by its path). A copy, not a symlink: python3 imports a
        # script's modules from its real folder, so through a link core/installed.py was the checkout's.
        checkout = os.path.join(box.home, "checkout")    # and as a checkout: not REPO, whose own config.json is the old place
        for copy in (app, checkout):
            for part in ("bin", "skills"):               # prwatch.py loads the jira scripts of skills/
                clone.tree(os.path.join(REPO, part), os.path.join(copy, part), ignore=shutil.ignore_patterns("__pycache__"))
        own = {"PR_WATCH_CONFIG": ""}                     # as the app starts it: the copy's default
        default = os.path.join(box.home, ".pr-watch", "config.json")   # an app's and a checkout's alike (core/home.py)
        self.assertEqual((box.config_of(), box.config_of(own, checkout), box.config_of(own, app)), (box.config, default, default))
        self.assertTrue(box.config_reads())
        self.assertFalse(box.config_reads(own, app), "the sandbox's config is not the app's")
        os.makedirs(os.path.dirname(default))
        shutil.copy(box.config, default)
        self.assertTrue(box.config_reads(own, app))

        class Started(Exception):
            """The server would start here: no server start, the suite's budget holds those."""
        with mock.patch.object(box, "read_cards") as read, mock.patch.object(sandbox.budget, "count"), \
                mock.patch.object(sandbox.subprocess, "Popen", side_effect=Started):
            self.assertRaises(Started, box.start_server, env={"PR_WATCH_CONFIG": os.path.join(box.home, "none.json")})
            read.assert_not_called()                      # no config there: its setup page, no read to say "no config"
            self.assertRaises(Started, box.start_server)
            read.assert_called_once_with(env=None, repo=sandbox.REPO)


class BusyMac(unittest.TestCase):
    """The queue item "the tests that fail only when the Mac is busy pass every time": what the harness itself does
    so a test holds while the suite runs at TEST_JOBS=6 beside a build."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)

    def test_a_config_edit_is_never_half_a_file_to_a_reader(self):
        """A dashboard or a watcher of the test reads config.json whenever it likes: an edit that truncated, then
        wrote, showed it an empty file now and then ("config.json does not parse" in Errors, settings gone)."""
        seen, done = [], threading.Event()

        def read():
            while not done.is_set():
                with open(self.box.config) as source:
                    seen.append(source.read())

        reader = threading.Thread(target=read)
        reader.start()
        try:
            for n in range(300):
                self.box.edit_config(lambda c: c.update(title="x" * (n % 50)))
        finally:
            done.set()
            reader.join()
        self.assertTrue(seen)
        self.assertEqual([text for text in seen if not text.strip().endswith("}")], [], "only whole files")

    @staticmethod
    def read_meanwhile(look, *writes):
        """What look() finds at the moment each write has opened its file and not written it yet (its json.dump)."""
        found, dump = [], json.dump

        def dump_after_a_look(data, out, **options):
            found.append(look())
            dump(data, out, **options)
        with mock.patch.object(json, "dump", dump_after_a_look):
            for write in writes:
                write()
        return found

    def test_a_state_file_the_test_puts_is_never_half_written_to_a_reader(self):
        """test_my_prs_auto_rebase_switch_next_to_the_title_and_what_it_did_on_the_card wrote rebase/api.json in place
        while a page listened: the stream saw the new file, the dashboard's read found it still empty, read_state kept
        it as api.json.broken, and the test's data went into that file: the card never showed the skip. That test puts
        it with put_state() now, which this holds to it: a read meanwhile sees the file as it was."""
        rebase = os.path.join(self.box.state, "rebase", "api.json")
        found = self.read_meanwhile(lambda: prwatch.read_state(rebase, state_dir=self.box.state),
                                    lambda: self.box.put_state("rebase/api.json", {"199": {"state": "skipped"}}),
                                    lambda: self.box.put_state("rebase/api.json", {"199": {"state": "rebased"}}))
        self.assertEqual(found, [{}, {"199": {"state": "skipped"}}])
        self.assertFalse(os.path.exists(rebase + ".broken"))
        self.assertEqual(prwatch.read_state(rebase), {"199": {"state": "rebased"}})

    def test_a_fixture_or_the_network_is_never_half_written_to_a_reader(self):
        """The fake gh's fixtures and network.json were written in place too, while a server reads them (a GitHub read
        every 20 s, the network every 0.5 s: an empty file is no network). Now whole: a read meanwhile sees the file as
        it was, and the fake gh's folder of repos (it reads every file there) never holds a file of the write."""
        fixture = os.path.join(self.box.fake, "fixtures", "repos", "acme__api.json")
        repos, listed = os.path.dirname(fixture), sorted(os.listdir(os.path.dirname(fixture)))

        def fixture_now():
            with open(fixture) as source:
                return json.load(source)["full_name"], sorted(os.listdir(repos))
        found = self.read_meanwhile(fixture_now, lambda: self.box.repo("acme/api", lambda d: d.update(behind={})),
                                    lambda: self.box.readable_repo("acme/new"))
        self.assertEqual(found, [("acme/api", listed)] * 2)
        self.assertEqual(sorted(os.listdir(repos)), sorted(listed + ["acme__new.json"]))
        self.box.network({"router": "a"})

        def network_now():
            with open(self.box.env["PR_WATCH_NETWORK"]) as source:
                return json.load(source)
        self.assertEqual(self.read_meanwhile(network_now, lambda: self.box.network({"router": "b"})), [{"router": "a"}])

    def test_a_state_file_the_test_puts_waits_for_pr_watchs_own_writer(self):
        """test_review_now_on_a_card_says_what_happens: Review now's start step takes its PR off queue.json (it reads,
        changes and writes the file under its lock) while the test puts a queue of its own there. Written past the
        lock, the test's queue was lost now and then, and its card never said "review: next in the background".
        put_state() takes the same lock: pr-watch's write lands first, then the test's."""
        path = os.path.join(self.box.state, "background", "queue.json")
        self.box.put_state("background/queue.json", [{"repo": "api", "pr": 215}])
        put = threading.Thread(target=self.box.put_state, args=("background/queue.json", [{"repo": "api", "pr": 209}]))
        with locked(path):                       # pr-watch's writer (bin/background.py queue()): it has read
            with open(path) as source:
                kept = [entry for entry in json.load(source) if entry["pr"] != 215]
            put.start()
            self.assertIsNone(self.box.within(lambda: not put.is_alive(), 0.5), "the test's write waits for the lock")
            prwatch.write_json(path, kept)                # then writes back what it read, 215 taken off
        put.join()
        with open(path) as source:
            self.assertEqual(json.load(source), [{"repo": "api", "pr": 209}])
        self.assertEqual([name for name in os.listdir(os.path.dirname(path)) if name.endswith(".tmp")], [], "whole")

    def test_a_fixture_change_waits_for_the_fake_ghs_own_writer(self):
        """test_one_pass_at_a_time_and_each_waiting_pr_checked_again_when_its_turn_comes: api #215's review session
        posts its lock; the fake gh logs it in mutations.log, then reads the repo's fixture, adds the review and writes
        the file, under its own lock. The test waits for that log line and pushes api #222 at once: written past the
        lock, the fake gh wrote back what it had read, the push was lost now and then, and 222 stayed queued.
        repo() takes the same lock: the fake gh's write lands first, then the test's change."""
        fixture = os.path.join(self.box.fake, "fixtures", "repos", "acme__api.json")

        def push(data):
            [pr] = [pr for pr in data["prs"] if pr["number"] == 215]
            pr["headRefOid"] = "f" * 40
        change = threading.Thread(target=self.box.repo, args=("acme/api", push))
        with self.box.fake_gh_lock():                     # the fake gh's writer (Locked): it has read
            with open(fixture) as source:
                data = json.load(source)
            change.start()
            self.assertIsNone(self.box.within(lambda: not change.is_alive(), 0.5), "the test's change waits")
            data["reviews"].setdefault("215", []).append({"id": 9001, "state": "CHANGES_REQUESTED"})
            sandbox.write_whole(fixture, data)            # then writes back what it read, the review added
        change.join()
        with open(fixture) as source:
            data = json.load(source)
        self.assertEqual(([r["id"] for r in data["reviews"]["215"]],
                          [pr["headRefOid"] for pr in data["prs"] if pr["number"] == 215]), ([9001], ["f" * 40]))
        with self.box.fake_gh_lock():                     # the very lock the fake gh takes
            post = subprocess.Popen([os.path.join(sandbox.FAKE_BIN, "gh"), "api", "-X", "POST",
                                     "repos/acme/api/pulls/215/reviews", "-f", "event=REQUEST_CHANGES"],
                                    env=self.box.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            self.addCleanup(post.kill)
            self.assertTrue(self.box.wait_for(self.box.calls), "it runs")
            self.assertIsNone(self.box.within(lambda: post.poll() is not None or self.box.mutations(), 0.5),
                              "and waits for the lock")
        _, err = post.communicate(timeout=60)
        self.assertEqual(post.returncode, 0, err)
        with open(fixture) as source:
            self.assertEqual(len(json.load(source)["reviews"]["215"]), 2)

    def test_a_clock_file_is_never_empty_to_a_running_loop(self):
        """test_a_read_github_does_not_answer_never_ends_the_loop_three_in_a_row_are_reported wrote its clock file in
        place while the review's status loop read it every 0.1 s: a look between the truncate and the write found it
        empty, prwatch.clock() took the Mac's real time, and the loop set its next try 10 days after the test's clock
        (the unanswered tries stopped short of 4). set_clock() replaces the file whole: a look already under way reads
        the old time whole, the next one the new time."""
        clock = os.path.join(self.box.tmp, "now")
        sandbox.set_clock(clock, "2026-09-25T10:00:00Z")
        with open(clock) as look:
            sandbox.set_clock(clock, "2026-09-25T10:02:00Z")
            self.assertEqual(look.read(), "2026-09-25T10:00:00Z", "the look under way: the old time, whole")
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": clock}):
            self.assertEqual(prwatch.clock(), prwatch.parse_stamp("2026-09-25T10:02:00Z"))
        self.assertEqual([name for name in os.listdir(self.box.tmp) if name.startswith("now")], ["now"])

    def test_gh_calls_side_by_side_each_move_a_slow_clock_on_once(self):
        """test_a_check_longer_than_the_interval_has_the_next_one_an_interval_after_its_end: the cards' read runs up
        to 12 gh calls side by side, and with FAKE_GH_SLOW each read the clock, then wrote it moved on through one .tmp
        file, outside any lock: two that read the same time moved it on once (or one died on the other's .tmp), and
        the check's end came out different from run to run. slow() moves it under the fake gh's own lock."""
        clock = os.path.join(self.box.tmp, "now")
        sandbox.set_clock(clock, "2026-09-25T10:00:00Z")
        env = dict(self.box.env, FAKE_GH_SLOW="10", PR_WATCH_NOW=clock)

        def call():
            started = subprocess.Popen([os.path.join(sandbox.FAKE_BIN, "gh"), "--version"], env=env,
                                       stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            self.addCleanup(started.kill)
            return started
        def read_clock():
            with open(clock) as source:
                return source.read()
        with self.box.fake_gh_lock():                     # the fake gh's writer (Locked) is busy
            held = call()
            self.assertTrue(self.box.wait_for(self.box.calls), "it runs")
            self.assertIsNone(self.box.within(lambda: read_clock() != "2026-09-25T10:00:00Z", 0.5),
                              "the clock waits for the lock")
        side_by_side = [held] + [call() for _ in range(12)]
        self.assertEqual([each.communicate(timeout=60)[1] for each in side_by_side], [""] * 13)
        self.assertEqual([each.returncode for each in side_by_side], [0] * 13)
        self.assertEqual(read_clock(), "2026-09-25T10:02:10Z", "13 calls, 10 s each")

    def test_a_flaky_entry_waits_for_the_fake_ghs_own_writer(self):
        """The tests wrote fixtures/flaky.json in place while a loop's gh ran: the fake gh reads it, counts a try down
        and writes it back, under its own lock (flaky()). Read empty, it died on it; written back over the test's
        entries, it lost them. box.flaky() takes the same lock and writes the file whole."""
        flaky = os.path.join(self.box.fake, "fixtures", "flaky.json")
        entry = {"match": "pr view 215", "times": 2, "error": "HTTP 500: Internal Server Error"}
        setting = threading.Thread(target=self.box.flaky, args=(entry,))
        with self.box.fake_gh_lock():                     # the fake gh's writer: it has read the file
            setting.start()
            self.assertIsNone(self.box.within(lambda: not setting.is_alive(), 0.5), "the test's entry waits")
            self.assertFalse(os.path.exists(flaky))
        setting.join()
        view = subprocess.run([os.path.join(sandbox.FAKE_BIN, "gh"), "pr", "view", "215", "-R", "acme/api", "--json",
                               "number"], env=self.box.env, capture_output=True, text=True, timeout=60)
        self.assertIn("HTTP 500", view.stderr)
        with open(flaky) as source:
            self.assertEqual(json.load(source), [dict(entry, times=1)], "one try counted down")

    def test_within_says_nothing_happened_in_its_time_and_wait_for_waits_longer(self):
        counts = counting(self)
        started = time.time()
        self.assertIsNone(self.box.within(lambda: False, 0.3, 0.05))
        self.assertLess(time.time() - started, 5)
        self.assertEqual(self.box.within(lambda: "now", 0.3), "now")
        self.assertEqual(self.box.wait_for(lambda: "at once", timeout=1), "at once")
        with mock.patch.object(browser, "PATIENCE", 0.4), mock.patch("sys.stderr", new_callable=io.StringIO) as said:
            started = time.time()                         # a wait that names 0.1 s still waits PATIENCE
            self.assertIsNone(self.box.wait_for(lambda: False, timeout=0.1, step=0.05))
            line = sys._getframe().f_lineno - 1
            self.assertGreaterEqual(time.time() - started, 0.4)
        self.assertEqual(said.getvalue(), f"gave up waiting: test_harness.py:{line}\n", "the line to cut next")
        self.assertEqual(counts()["waits_given_up"], 1, "only wait_for's wait given up is counted, never within()'s")

    def test_a_child_that_ended_is_not_alive_before_it_is_waited_for(self):
        """test_update's restart of a dashboard on older code: the server the test started and stopped stayed alive
        (kill(0) finds it until its parent waits for it), and the wait for its end gave up after 60 s."""
        child = subprocess.Popen(["/bin/sleep", "60"])
        self.addCleanup(child.wait)
        self.addCleanup(child.kill)
        self.assertTrue(alive(child.pid))
        child.terminate()
        self.assertTrue(self.box.within(lambda: not alive(child.pid), 5), "ended, not yet waited for")
        self.assertEqual(child.wait(timeout=5), -signal.SIGTERM, "still its parent's to wait for")

    @unittest.skipUnless(browser.available(), "Google Chrome is not installed")
    def test_a_chrome_that_dies_while_it_starts_is_started_again(self):
        """Seen: "Chrome closed the pipe" in Browser() itself, three tests of one part in a row, on a busy Mac."""
        tries = os.path.join(self.box.home, "chrome-tries")
        fake = os.path.join(self.box.home, "chrome")
        with open(fake, "w") as out:                      # the first start dies at once, the second is Chrome
            out.write(f'#!/bin/sh\necho start >> "{tries}"\n[ "$(wc -l < "{tries}")" -gt 1 ] || exit 1\n'
                      f'exec "{browser.CHROME}" "$@"\n')
        os.chmod(fake, 0o755)
        with mock.patch.object(browser, "CHROME", fake):
            chrome = browser.Chrome()                     # a Chrome of its own, not this process's
        self.addCleanup(chrome.close)
        page = browser.Browser(self.box, chrome=chrome)
        self.addCleanup(page.close)
        self.assertEqual(page.js("1 + 1"), 2)
        with open(tries) as source:
            self.assertEqual(len(source.read().splitlines()), 2)


class InstallCopies(unittest.TestCase):
    """The queue item "the test suite sets up once per class": install.sh runs once per starting state, and every
    sandbox that starts the same way gets a copy of what it did, every path moved to its own folder."""

    def setUp(self):
        own_store(self)
        self.counts = counting(self)

    def box(self, at=None):
        box = Sandbox(at=at)
        self.addCleanup(box.close)
        return box

    def same(self, box):
        """The sandbox's files, its own folder, id and times written alike, without the fake gh's lock."""
        found = {}
        for path, (kind, mode, data) in installs.files(box.home).items():
            if not path.endswith(".lock"):
                path, data = installs.general(box, path, data)
                found[path] = (kind, mode, data)
        return found

    def test_a_copy_is_the_install_with_every_path_moved_to_its_own_folder(self):
        # one start for both: the copy keeps the times the install wrote, and same() reads each time as its distance
        # from its sandbox's start (seen: two sandboxes made a second apart on a busy Mac, {{start+0s}} != +1s)
        real = self.box()
        copied = self.box(real.filled)
        first, second = real.install(), copied.install()
        self.assertEqual(self.counts()["installs"], 1, "the second sandbox starts the same way: a copy")
        self.assertEqual(self.counts()["install_copies"], 1)
        self.assertEqual(installs.strays(copied.home), [])
        self.assertEqual(self.same(copied), self.same(real))
        self.assertEqual(second.returncode, 0)
        self.assertEqual(second.stdout, first.stdout.replace(real.home, copied.home).replace(real.id, copied.id))
        self.assertIn(copied.home, second.stdout)
        plist = os.path.join(copied.home, "Library", "LaunchAgents", f"test.pr-watch.{copied.id}.plist")
        with open(plist) as source:
            self.assertIn(f"<string>{copied.home}/state</string>", source.read())
        changes = [call for call in copied.launchctl() if call[0] != "print"]   # print is a read: core/movehome.py asks
        self.assertEqual(changes[-1], ["bootstrap", f"gui/{os.getuid()}", plist])     # launchd which watcher is loaded

    def test_a_sandbox_that_starts_otherwise_installs_for_real(self):
        self.box().install()
        manual = self.box()
        manual.edit_config(lambda c: c.update(check_interval=0))
        manual.install()
        self.assertEqual(self.counts()["installs"], 2)
        plist = os.path.join(manual.home, "Library", "LaunchAgents", f"test.pr-watch.{manual.id}.plist")
        with open(plist) as source:
            self.assertRegex(source.read(), r"<key>RunAtLoad</key>\s*<false/>")
        self.assertFalse(os.path.exists(os.path.join(manual.state, ".pr-watchd.check-now")))

    def test_an_install_that_leaves_the_watcher_running_is_never_copied(self):
        self.box().install(env={})                        # the fake launchd runs the watcher's first cycle
        self.box().install(env={})
        self.assertEqual(self.counts()["installs"], 2)
        self.assertEqual(glob.glob(os.path.join(installs.store(), "*", "install.json")), [])

    def test_a_sandbox_whose_dashboard_runs_installs_for_real_and_keeps_nothing(self):
        busy = self.box()
        busy.start_server()                               # it writes into the state folder whenever it likes
        busy.install()
        self.assertEqual(glob.glob(os.path.join(installs.store(), "*", "install.json")), [])
        self.box().install()
        self.assertEqual(self.counts()["installs"], 2)

    def test_a_copy_that_names_another_folder_or_points_outside_is_refused(self):
        real = self.box()
        real.install()
        kept = glob.glob(os.path.join(installs.store(), "*", "files", "*"))   # the template's files
        self.assertTrue(kept)
        for path in kept:
            with open(path, "ab") as out:
                out.write(b"\n/private/tmp/pr-watch-sandbox-elsewhere/state\n")
        with self.assertRaisesRegex(AssertionError, r"a copied install names what is not its own: .*"
                                                    r"names pr-watch-sandbox-elsewhere"):
            self.box().install()
        os.symlink("/etc", os.path.join(real.home, "outside"))
        os.symlink(os.path.join(REPO, "skills"), os.path.join(real.home, "skills"))   # the repo: its own
        self.assertEqual(installs.strays(real.home), ["outside points to /etc"])


class RepoCopies(unittest.TestCase):
    """The queue item "the full suite runs in under 15 min": test_update's Copies made a copy of this repo, committed
    it and cloned it twice for every test (about 2.5 s); now the run's first test makes the repos and every later one
    gets a copy, every path moved to its own folder (tests/repocopies.py)."""
    REPOS = ("src", "remote.git", "installed")

    def setUp(self):
        own_store(self)
        self.made = []

    def git(self, where, *args):
        return subprocess.run(GIT + ["-C", where, *args], check=True, capture_output=True, text=True).stdout.strip()

    def home(self):
        home = os.path.realpath(tempfile.mkdtemp(prefix="pr-watch-sandbox-"))
        self.addCleanup(shutil.rmtree, home, True)
        return home

    def repos(self, home):
        """src with one tagged commit, pushing to remote.git, and installed, a clone of it, as made() leaves them."""
        def make():
            self.made.append(home)
            src = os.path.join(home, "src")
            os.makedirs(src)
            with open(os.path.join(src, "README.md"), "w") as out:
                out.write("v1\n")
            self.git(src, "init", "-q")
            self.git(src, "add", "-A")
            self.git(src, "commit", "-q", "-m", "v1")
            self.git(src, "tag", "-a", "v1.0.0", "-m", "Release v1.0.0")
            self.git(home, "clone", "-q", "--bare", src, os.path.join(home, "remote.git"))
            self.git(src, "remote", "add", "origin", os.path.join(home, "remote.git"))
            self.git(src, "fetch", "-q", "origin")
            self.git(home, "clone", "-q", os.path.join(home, "remote.git"), os.path.join(home, "installed"))
            return {"v1": self.git(src, "rev-parse", "HEAD")}
        return repocopies.made(home, "repos", self.REPOS, make)

    def test_a_later_sandbox_gets_a_copy_with_its_own_paths(self):
        first, later = self.home(), self.home()
        made, copied = self.repos(first), self.repos(later)
        self.assertEqual(self.made, [first], "the later one is a copy")
        self.assertEqual(copied, made)
        src, remote, installed = (os.path.join(later, name) for name in self.REPOS)
        self.assertEqual(self.git(src, "config", "remote.origin.url"), remote)
        self.assertEqual(self.git(installed, "config", "remote.origin.url"), remote)
        self.assertEqual(self.git(installed, "rev-parse", "HEAD"), made["v1"])
        self.assertEqual(self.git(installed, "status", "--porcelain"), "")
        template = os.path.join(installs.store(), "repos")
        objects = [os.path.join(template, "remote.git", "objects")] + [os.path.join(template, name, ".git", "objects")
                                                                        for name in ("src", "installed")]
        self.assertEqual([len(glob.glob(os.path.join(folder, "pack", "*.pack"))) for folder in objects], [1, 1, 1])
        self.assertEqual([glob.glob(os.path.join(folder, "??")) for folder in objects], [[], [], []],
                         "the template's objects are packed: a copy copies a few files")
        for path in repocopies.entries(later):
            with open(path, "rb") as source:
                self.assertNotIn(first.encode(), source.read(), path)
        with open(os.path.join(src, "README.md"), "a") as out:
            out.write("v2\n")
        self.git(src, "commit", "-q", "-am", "v2")
        self.git(src, "push", "-q", "origin", "main")
        self.assertEqual(self.git(remote, "rev-parse", "main"), self.git(src, "rev-parse", "HEAD"))
        self.assertEqual(self.git(os.path.join(first, "remote.git"), "rev-parse", "main"), made["v1"],
                         "the push went to the copy's own remote")

    def test_a_copy_that_still_names_the_sandbox_that_made_it_is_refused(self):
        first = self.home()
        self.repos(first)
        with open(os.path.join(installs.store(), "repos", "remote.git", "description"), "a") as out:
            out.write(f"made in {os.path.basename(first)}\n")
        with self.assertRaisesRegex(AssertionError, r"a copied repo names the sandbox that made it: .*description"):
            self.repos(self.home())
        os.symlink(os.path.join(first, "src"), os.path.join(installs.store(), "repos", "src", "elsewhere"))
        os.remove(os.path.join(installs.store(), "repos", "remote.git", "description"))
        later = self.home()
        self.repos(later)
        self.assertEqual(os.readlink(os.path.join(later, "src", "elsewhere")), os.path.join(later, "src"),
                         "a link into the sandbox that made them is moved too")

    def test_a_make_that_fails_keeps_nothing_and_the_next_sandbox_makes_them(self):
        def broken():
            raise RuntimeError("git failed")
        with self.assertRaisesRegex(RuntimeError, "git failed"):
            repocopies.made(self.home(), "repos", self.REPOS, broken)
        self.assertFalse(os.path.exists(os.path.join(installs.store(), "repos", "made.json")))
        later = self.home()
        self.repos(later)
        self.assertEqual(self.made, [later])


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):                         # no line per request in the test's output
        pass


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class PrivateWindows(unittest.TestCase):
    """The same queue item: one Chrome per test process, each page a browser context of its own."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        folder = os.path.join(self.box.home, "site")
        os.mkdir(folder)
        with open(os.path.join(folder, "index.html"), "w") as out:
            out.write("<!doctype html><title>a page</title>")
        server = ThreadingHTTPServer(("127.0.0.1", 0), lambda *a: Quiet(*a, directory=folder))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.url = f"http://127.0.0.1:{server.server_address[1]}/"
        shared = mock.patch.dict(browser.SHARED, clear=True)   # this test's Chrome, closed with it
        shared.start()
        self.addCleanup(shared.stop)
        self.addCleanup(browser.close_shared)
        self.counts = counting(self)

    def page(self):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(self.url)
        return page

    def test_storage_set_in_one_page_is_not_seen_in_the_next(self):
        first = self.page()
        first.js("localStorage.setItem('theme', 'dark'); sessionStorage.setItem('tab', 'api');"
                 " document.cookie = 'seen=1'; 0")
        self.assertEqual(first.js("[localStorage.getItem('theme'), document.cookie]"), ["dark", "seen=1"])
        second = self.page()
        self.assertEqual(second.js("[localStorage.length, sessionStorage.length, document.cookie]"), [0, 0, ""])
        self.assertIs(second.chrome, first.chrome)
        self.assertEqual(self.counts()["chrome_starts"], 1, "one Chrome for both")
        first.close()
        self.assertEqual(second.js("document.title"), "a page", "closing a page leaves the others")

    def test_a_chrome_that_died_is_started_again_for_the_next_page(self):
        first = self.page()
        os.killpg(first.chrome.proc.pid, signal.SIGKILL)
        first.chrome.proc.wait(timeout=10)
        second = self.page()
        self.assertIsNot(second.chrome, first.chrome)
        self.assertEqual(second.js("document.title"), "a page")
        self.assertEqual({k: v for k, v in self.counts().items() if v}, {"pages": 2, "chrome_starts": 1,
                                                                         "chrome_restarts": 1})

    def test_chrome_ends_at_once_after_a_page_ran(self):
        """The full suite: three tests job runs under 15 min. Once a page had run, Chrome answered Browser.close and
        then took 10 s to end: every test process that opened a page ended 10 s late. Its folder is thrown away, so
        it is killed, helpers and all."""
        page = self.page()
        proc, folder = page.chrome.proc, page.chrome.folder
        started = time.time()
        browser.close_shared()
        self.assertLess(time.time() - started, 3)
        self.assertIsNotNone(proc.poll(), "Chrome ended")
        self.assertFalse(os.path.exists(folder))
        self.assertTrue(self.box.wait_for(lambda: not subprocess.run(["pgrep", "-g", str(proc.pid)], capture_output=True,
                                                                     text=True).stdout.split()), "no helper of it left")

    def test_a_page_closes_with_its_sandbox(self):
        box = Sandbox()
        self.addCleanup(box.close)
        page = browser.Browser(box)
        context = page.context
        box.close()
        self.assertIsNone(page.context)
        contexts = page.chrome.call("Target.getBrowserContexts")["browserContextIds"]
        self.assertNotIn(context, contexts)


class Budget(unittest.TestCase):
    """The same queue item: tests/run.sh counts a full run's installs, dashboard and Chrome starts, and a ratchet
    in tests/architecture.json lets them only go down."""

    def test_a_count_over_the_budget_fails_and_one_under_it_says_how_to_lower_it(self):
        kept = {"installs": 10, "server_starts": 20, "chrome_starts": 5}
        found = dict.fromkeys(budget.HELD + budget.SAID, 0)
        self.assertEqual(budget.check(dict(found, **kept), kept), (True, []))
        ok, lines = budget.check(dict(found, **dict(kept, installs=11)), kept)
        self.assertFalse(ok)
        self.assertEqual(lines, ['FAIL 11 installs, the budget is 10: a test that needs one more says why in '
                                 'DECISIONS.md and raises "suite" in tests/architecture.json'])
        ok, lines = budget.check(dict(found, **dict(kept, chrome_starts=4, chrome_restarts=3)), kept)
        self.assertTrue(ok, "a Chrome started again is said, not held")
        self.assertEqual(lines, ["     4 Chrome starts, fewer than the budget's 5: "
                                 "python3 tests/budget.py --lower 10 20 4"])

    def test_a_sandbox_counts_its_installs_and_dashboard_starts(self):
        counts = counting(self)
        box = Sandbox()
        self.addCleanup(box.close)
        for looks in ("--help", "--check", "--dry-run"):  # install nothing
            box.run(["./install.sh", looks])
        box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        box.start_server()
        self.assertEqual({k: v for k, v in counts().items() if v}, {"installs": 1, "server_starts": 1})
        self.assertEqual(budget.said(counts()), "1 installs · 1 dashboard starts · 0 Chrome starts")

    def test_the_lower_counts_go_into_the_baseline_and_never_a_higher_one(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-budget-")
        self.addCleanup(shutil.rmtree, folder, True)
        baseline = os.path.join(folder, "architecture.json")
        with open(baseline, "w") as out:
            json.dump({"gh_runs": 8, "suite": {"installs": 10, "server_starts": 20, "chrome_starts": 5}}, out)
        with mock.patch.object(budget, "BASELINE", baseline), mock.patch("sys.stdout"):
            budget.main(["--lower", "9", "25", "5"])
            self.assertEqual(budget.kept(), {"installs": 9, "server_starts": 20, "chrome_starts": 5})
            counts = os.path.join(folder, "counts")
            os.mkdir(counts)
            with open(os.path.join(counts, "1.txt"), "w") as out:
                out.write("installs\n" * 10)
            self.assertEqual(budget.main(["--check", counts]), 0, "a run of some tests holds nothing")
            self.assertEqual(budget.main(["--check", counts, "--full"]), 1)
        with open(baseline) as source:
            self.assertEqual(json.load(source)["gh_runs"], 8, "the other counts stay")

    def test_the_run_s_minutes_come_first_and_are_said_never_held(self):
        found = dict.fromkeys(budget.HELD + budget.SAID, 0)
        self.assertEqual(budget.said(dict(found, installs=2), took=754.2),
                         "12.6 min · 2 installs · 0 dashboard starts · 0 Chrome starts")
        self.assertEqual(budget.said(dict(found, waits_given_up=2)),
                         "0 installs · 0 dashboard starts · 0 Chrome starts · 2 waits given up")
        self.assertEqual(budget.check(dict(found, waits_given_up=2), dict.fromkeys(budget.HELD, 0)), (True, []),
                         "said, never held")
        folder = tempfile.mkdtemp(prefix="pr-watch-budget-")
        self.addCleanup(shutil.rmtree, folder, True)
        with mock.patch("sys.stdout", new_callable=io.StringIO) as out:
            self.assertEqual(budget.main(["--check", folder, "--took", "1800"]), 0)
        self.assertEqual(out.getvalue(), "     30.0 min · 0 installs · 0 dashboard starts · 0 Chrome starts\n")
        with self.assertRaises(SystemExit), mock.patch("sys.stdout"):
            budget.main(["--check", folder, "--took", "soon"])


class ReadOnlyClasses(unittest.TestCase):
    """Queue item "A test class whose page tests only read starts its sandbox and dashboard once" (the maintainer,
    2026-10-13: "yes" to one server per test class for tests that only read; cleanup stays per test): a ReadOnly
    class (tests/readonly.py) starts its dashboard once for all its tests, runs as one part, and a test of it that
    writes fails, saying what it changed."""

    class Shares(ReadOnly):
        """One sandbox and one dashboard for its tests, for the runs below: one test reads, each other changes one
        thing (a class in a class: no other run collects it)."""

        @classmethod
        def setUpClass(cls):
            cls.box = Sandbox()
            cls.addClassCleanup(cls.box.close)
            cls.serve()
            cls.box.put_state("kept.json", {})

        def setUp(self):                                  # its own, with no super().setUp(): checked all the same
            self.started = True

        def test_reads(self):
            urllib.request.urlopen(f"{self.base}/api/status?t={self.token}", timeout=browser.PATIENCE).read()
            self.box.read("config.json")
            self.box.run(["gh", "api", "repos/acme/api"])
            self.box.run(["launchctl", "print", f"gui/0/test.pr-watch.{self.box.id}"])
            for kept in (os.path.join(self.box.state, "gh-etags", "read.json"), self.box.config + ".lock"):
                os.makedirs(os.path.dirname(kept), exist_ok=True)   # what a read writes by itself
                with open(kept, "w") as out:
                    out.write("{}")

        def test_writes_a_file(self):
            self.box.put_state("ui.json", {"theme": "dark"})

        def test_deletes_a_file(self):
            os.remove(os.path.join(self.box.state, "kept.json"))

        def test_changes_the_fake_github(self):
            self.box.run(["gh", "api", "-X", "POST", "repos/acme/api/issues/209/comments", "-f", "body=Looks good."])

        def test_loads_a_job(self):
            self.box.run(["launchctl", "bootout", f"gui/0/test.pr-watch.{self.box.id}"])

    class NoBox(ReadOnly):
        def test_nothing(self):
            pass

    def run_class(self, case):
        """The class's tests run as one part does: {test name: its failure's message, or "" when it passed}."""
        suite = unittest.TestLoader().loadTestsFromTestCase(case)
        names = unittest.TestLoader().getTestCaseNames(case)   # read first: a suite lets go of each test it ran
        result = unittest.TextTestRunner(stream=io.StringIO(), verbosity=0).run(suite)
        said = {test.id().rsplit(".", 1)[1]: message for test, message in result.failures + result.errors}
        return {name: said.get(name, "") for name in names}

    def test_a_test_that_writes_fails_and_says_what_it_changed_and_a_read_passes(self):
        counts = counting(self)
        said = self.run_class(self.Shares)
        self.assertEqual(said["test_reads"], "", "a page's read, gh's and launchctl's reads, a file read, gh's kept "
                                                 "answers and a lock file: no change")
        for name, change in (("test_writes_a_file", "made: state/ui.json"),
                             ("test_deletes_a_file", "deleted: state/kept.json"),
                             ("test_changes_the_fake_github", "mutations.log: POST repos/acme/api/issues/209/comments"),
                             ("test_loads_a_job", "launchctl.log: bootout gui/0/test.pr-watch.")):
            with self.subTest(name):
                self.assertIn(f"tests.test_harness.ReadOnlyClasses.Shares.{name} changed the sandbox its class shares",
                              said[name])
                self.assertIn("\n  " + change, said[name])
        self.assertEqual(counts()["server_starts"], 1, "one dashboard for the class's five tests")

    def test_a_class_without_its_sandbox_says_so(self):
        self.assertIn("NoBox: a ReadOnly class makes its sandbox (cls.box) in setUpClass",
                      self.run_class(self.NoBox)["test_nothing"])

    def test_it_runs_as_one_part(self):
        with mock.patch.object(sys, "path", list(sys.path)), mock.patch("sys.stdout", new_callable=io.StringIO) as out:
            parallel.listing(["test_harness.ReadOnlyClasses.Shares"])
        self.assertEqual({(line["shared"], line.get("whole")) for line in map(json.loads, out.getvalue().splitlines())},
                         {(True, True)})
        tests = [{"id": f"tests.test_a.{name}.test_{n}", "class": f"tests.test_a.{name}", "shared": True,
                  "whole": name == "Reads"} for name in ("Pages", "Reads") for n in range(30)]
        self.assertEqual([(label, len(ids)) for label, ids in parallel.plan(tests, part=6, shared_part=12)], [
            ("test_a.Reads", 30), ("test_a.Pages 1/3", 10), ("test_a.Pages 2/3", 10), ("test_a.Pages 3/3", 10)],
                         "one part, started first: it does not end the run last")


# imports the standard modules and pr-watch's own, and says its cache folder and how many modules it compiled
COMPILES = """
import importlib._bootstrap_external as loader, sys
compiled, plain = [], loader.SourceLoader.source_to_code
loader.SourceLoader.source_to_code = lambda self, data, path, *a, **k: compiled.append(path) or plain(self, data, path, *a, **k)
sys.path.insert(0, sys.argv[1])
import json, subprocess, prwatch
print(sys.pycache_prefix, len(compiled))
"""


class Bytecode(unittest.TestCase):
    """The suite-speed item: Apple's python3 keeps its compiled modules under ~/Library/Caches, and each sandbox has a
    HOME of its own, so each of its processes compiled again every module it imported (a third of a fake gh call).
    tests/run.sh compiles them once into a folder of the run (tests/bytecode.py), and every process reads them."""

    @classmethod
    def setUpClass(cls):
        """The modules compiled once for the class, as tests/run.sh does for a run (the standard library: seconds)."""
        cls.folder = tempfile.mkdtemp(prefix="pr-watch-bytecode-")
        cls.addClassCleanup(shutil.rmtree, cls.folder, True)
        made = subprocess.run([sys.executable, os.path.join(TESTS, "bytecode.py"), cls.folder], capture_output=True,
                              text=True)
        assert made.returncode == 0, made.stdout + made.stderr

    def compiled_box(self):
        """A sandbox of a run whose modules are compiled into the class's folder."""
        with mock.patch.dict(os.environ, {bytecode.PREFIX: self.folder}):
            box = Sandbox()
        self.addCleanup(box.close)
        return box

    def test_a_sandbox_process_reads_the_run_s_compiled_modules_and_compiles_none(self):
        probe = self.compiled_box().run(["/usr/bin/python3", "-c", COMPILES, os.path.join(REPO, "bin")])
        self.assertEqual(probe.returncode, 0, probe.stderr)
        self.assertEqual(probe.stdout.split(), [self.folder, "0"], "every module read from the run's folder")

    def test_a_job_the_fake_launchd_starts_reads_the_run_s_folder_too(self):
        """The watcher a test's install loads runs with the plist's environment, and the sandbox's switches on top."""
        folder = tempfile.mkdtemp(prefix="pr-watch-bytecode-")
        self.addCleanup(shutil.rmtree, folder, True)
        with mock.patch.dict(os.environ, {bytecode.PREFIX: folder}):
            box = Sandbox()
        self.addCleanup(box.close)
        said, plist = os.path.join(box.home, "prefix.txt"), os.path.join(box.home, "probe.plist")
        with open(plist, "wb") as out:
            plistlib.dump({"Label": "test.probe", "RunAtLoad": True,
                           "EnvironmentVariables": {"PATH": f"{sandbox.FAKE_BIN}:/usr/bin:/bin"},
                           "ProgramArguments": ["/usr/bin/python3", "-c", "import sys; open(sys.argv[1], 'w')"
                                                ".write(str(sys.pycache_prefix))", said]}, out)
        loaded = box.run([box.env["PR_WATCH_LAUNCHCTL"], "bootstrap", f"gui/{os.getuid()}", plist])
        self.assertEqual(loaded.returncode, 0, loaded.stderr)
        self.assertEqual(box.wait_for(lambda: os.path.exists(said) and box.read("prefix.txt")), folder)

    def fake_call(self, *args):
        """A call of a fake (tests/fake-gh) in a compiled_box(), each module's import said on stderr: (the call, the
        modules it imported)."""
        call = self.compiled_box().run([os.path.join(sandbox.FAKE_BIN, args[0]), *args[1:]],
                                       env={"PYTHONPROFILEIMPORTTIME": "1", "PYTHONVERBOSE": "1"})
        imported = {line.rsplit("|", 1)[-1].strip() for line in call.stderr.splitlines()
                    if line.startswith("import time:")}
        return call, imported

    def assert_read_compiled(self, call, module):
        """The call read `module` from the class's compiled folder (PYTHONVERBOSE says where it read each one)."""
        self.assertRegex(call.stderr, r"code object from '" + re.escape(self.folder) + r"/.*" + module
                         + r"\.cpython-\d+\.pyc'", "read from the run's folder")

    def test_a_fake_gh_call_reads_its_code_compiled_and_imports_only_what_it_uses(self):
        """The full suite: three tests job runs under 15 min. The cards' read makes about forty fake gh calls; each
        compiled the whole fake again (a script is never read from a cache) and imported subprocess, shutil, hashlib,
        datetime and site for the few calls that use them. tests/fake-gh/gh only starts fakegh.py, a module, with -S."""
        call, imported = self.fake_call("gh", "pr", "list", "-R", "acme/api", "--json", "number")
        self.assertEqual(call.returncode, 0, call.stderr)
        self.assertIn(215, [pr["number"] for pr in json.loads(call.stdout)])
        self.assert_read_compiled(call, "fakegh")
        self.assertIn("fakegh", imported)
        self.assertEqual(imported & {"site", "subprocess", "shutil", "hashlib", "datetime"}, set())

    def test_a_fake_tmux_call_reads_its_code_compiled_and_imports_only_what_it_uses(self):
        """The same item: a watcher cycle that starts a pass makes about twenty fake tmux calls, each 38 ms of CPU
        with the whole fake compiled again. tests/fake-gh/tmux only starts faketmux.py, a module, with -S: 28 ms."""
        call, imported = self.fake_call("tmux", "-L", "pr-watch", "has-session", "-t", "=nothing")
        self.assertEqual((call.returncode, call.stdout), (1, ""), "no such session")
        self.assert_read_compiled(call, "faketmux")
        self.assertIn("faketmux", imported)
        self.assertEqual(imported & {"site", "subprocess", "signal", "select"}, set())

    def test_outside_a_run_a_sandbox_names_no_cache_folder(self):
        with mock.patch.dict(os.environ):
            os.environ.pop(bytecode.PREFIX, None)
            self.assertEqual(bytecode.environment(), {})
            box = Sandbox()
        self.addCleanup(box.close)
        self.assertNotIn(bytecode.PREFIX, box.env)


if __name__ == "__main__":
    unittest.main()
