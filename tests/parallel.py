#!/usr/bin/python3
"""Runs the tests side by side for tests/run.sh: one unittest process per job, several jobs at once.

    tests/parallel.py                   every tests/test_*.py, and each feature's own bin/<feature>/tests/test_*.py
    tests/parallel.py test_server ...   those modules (or any unittest name, e.g. test_server.Changes; a feature's
                                        own by its name: errors.tests, errors.tests.test_plugin)

A job is a part of one test class: every class is cut into parts of at most PART tests, dealt out in turn (the
1st test to part 1, the 2nd to part 2 ...), so no module and no class sets the wall time; a class that runs whole
(below) starts first, before the parts, so it does not either. A class with a shared
fixture (setUpClass) sets it up once per part, so its parts are larger (SHARED_PART): its dashboard starts once per
part, with the cards' read before it. A class whose tests only read (tests/readonly.py: each test is checked for what
it left) is one part: its sandbox and its dashboard once for the whole class. install.sh runs once per starting
state for the whole run and every other part gets a copy of it (tests/installs.py, PR_WATCH_TEST_INSTALLS from
tests/run.sh), and a part starts one Chrome, each test's page a private window of its own (tests/browser.py). The
jobs start in the listing's order, at most TEST_JOBS at once: by default the CPU count minus one; TEST_JOBS=1 runs
them one after the other. Each test's seconds are written down (tests/slowest.py): tests/run.sh names the slowest
after the run.

Each job has a folder of its own inside this process's TMPDIR: its TMPDIR, with its HOME in it (no test sees the
real home folder). It is removed when the job leaves it empty; anything left stays there, and tests/run.sh, which
gives this process a TMPDIR of its own, reports it. No job shows a notification on the Mac's screen: its
notifications go to a log in its folder (PR_WATCH_NOTIFIER_LOG), and tests/noscreen comes first on its PATH, so a
test that would still run osascript or terminal-notifier is refused there and fails its job. Each test sandbox has
its own dashboard ports (tests/sandbox.py), so jobs never take each other's. On Ctrl-C (it reaches the jobs too) or
SIGTERM no new job starts, and the running ones are waited for: they close their sandboxes first.

The jobs' outputs come in a fixed order, each one whole, as soon as it and the jobs before it are done; a
failed job's output comes at the end. The last lines add up every job in unittest's words: "Ran N tests in
X.XXXs" (the wall time), then "OK" or "FAILED (failures=1)".
"""
import glob
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
PART = 6
SHARED_PART = 12                                      # a class with a setUpClass: test_pages.Pages, test_app.Built ...
TIMED = os.path.join(TESTS, "slowest.py")            # runs a job as -m unittest does, each test's seconds written down
NO_SCREEN = os.path.join(TESTS, "noscreen")          # osascript and terminal-notifier that refuse, first on PATH
NOTICES, SHOWN = "notifications.log", "screen.log"   # in a job's folder: its notifications, and what it tried to show
FAILED_LOAD = "unittest.loader._FailedTest."        # a name unittest could not load: run as its own job
RAN = re.compile(r"^Ran (\d+) tests? in ", re.M)
RESULT = re.compile(r"^(OK|FAILED)(?: \((.*)\))?$", re.M)
COUNTS = ("failures", "errors", "skipped", "expected failures", "unexpected successes")   # unittest's order
TRAILER = "\n" + "-" * 70 + "\nRan "


def listing(names):
    """Prints the tests of the names (every tests/test_*.py without any) as JSON lines, in unittest's order:
    each test's id, its class and whether that class sets up a shared fixture (setUpClass). This imports the test
    modules, so it runs in a process of its own. A name that does not load is listed as it is, so its job shows the
    error."""
    sys.path.insert(0, REPO)
    sys.path.append(BIN)                              # a feature's own tests: <feature>.tests.test_x
    if names:
        suites = [(full(name), suite(name)) for name in names]
    else:
        suites = [(None, unittest.TestLoader().discover(folder, pattern="test_*.py", top_level_dir=top))
                  for folder, top in [(TESTS, REPO)] + [(os.path.dirname(path), BIN) for path in feature_tests()]]

    def flat(group):
        for item in group:
            yield from flat(item) if isinstance(item, unittest.TestSuite) else [item]
    for name, tests in suites:
        for test in flat(tests):
            if test.id().startswith(FAILED_LOAD):
                failed = name or test.id()[len(FAILED_LOAD):]
                print(json.dumps({"id": failed, "class": failed}))
            else:
                print(json.dumps({"id": test.id(), "class": test.id().rsplit(".", 1)[0], "shared": shared(test),
                                  **({"whole": True} if whole(test) else {})}))


def feature_tests():
    """Each feature's own tests: bin/<feature>/tests/__init__.py, in order (ARCHITECTURE.md)."""
    return sorted(glob.glob(os.path.join(BIN, "*", "tests", "__init__.py")))


def full(name):
    """A test name as unittest finds it: tests.<name>, but a feature's own (errors.tests...) as it is."""
    first = name.split(".")[0]
    return name if os.path.isfile(os.path.join(BIN, first, "tests", "__init__.py")) else "tests." + name


def suite(name):
    """unittest's tests of a name; a feature's whole tests folder (errors.tests) is discovered."""
    folder = os.path.join(BIN, name.split(".")[0], "tests")
    if name.endswith(".tests") and name.count(".") == 1 and os.path.isfile(os.path.join(folder, "__init__.py")):
        return unittest.TestLoader().discover(folder, pattern="test_*.py", top_level_dir=BIN)
    return unittest.TestLoader().loadTestsFromName(full(name))


def shared(test):
    """True when the test's class sets up a fixture for all its tests (its own setUpClass)."""
    return type(test).setUpClass.__func__ is not unittest.TestCase.setUpClass.__func__


def whole(test):
    """True when the test's class only reads (tests/readonly.py ReadOnly): it runs as one part."""
    return getattr(type(test), "WHOLE", False)


def plan(tests, part=PART, shared_part=SHARED_PART):
    """[(label, [test ids])]: each class cut into parts of at most `part` tests, `shared_part` for a class with a
    shared fixture, in the listing's order; a class that only reads is one part, and those come first."""
    classes, sizes = {}, {}
    for test in tests:
        classes.setdefault(test["class"], []).append(test["id"])
        sizes[test["class"]] = None if test.get("whole") else shared_part if test.get("shared") else part
    wholes, jobs = [], []
    for name, ids in classes.items():
        label = name[len("tests."):] if name.startswith("tests.") else name
        if sizes[name] is None:
            wholes.append((label, ids))
            continue
        count = -(-len(ids) // sizes[name])
        for index in range(count):
            jobs.append((f"{label} {index + 1}/{count}" if count > 1 else label, ids[index::count]))
    return wholes + jobs


def counts(output):
    """(tests run, {"failures": 1, ...}, passed) from a job's output; no summary at all counts as one error."""
    ran, result = RAN.findall(output), RESULT.findall(output)
    if not ran or not result:
        return 0, {"errors": 1}, False
    found = {}
    for pair in filter(None, (result[-1][1] or "").split(", ")):
        key, _, value = pair.partition("=")
        found[key] = int(value)
    return int(ran[-1]), found, result[-1][0] == "OK"


def total(results, seconds):
    """The last lines: every job's tests and counts added up, in unittest's words."""
    ran, found, passed = 0, {}, True
    for tests, numbers, ok in results:
        ran += tests
        passed = passed and ok
        for key, value in numbers.items():
            found[key] = found.get(key, 0) + value
    details = ", ".join(f"{key}={found[key]}" for key in COUNTS if found.get(key))
    word = "OK" if passed else "FAILED"
    return (f"{'-' * 70}\nRan {ran} test{'' if ran == 1 else 's'} in {seconds:.3f}s\n\n"
            f"{word}{f' ({details})' if details else ''}")


def isolated(name, args, tests=None, **how):
    """Runs Python with the args in a new folder named name-XXXXXXXX inside this process's TMPDIR: that folder is
    its TMPDIR, and an empty folder in it its HOME. Both are removed if it left them empty. A run that tried to show
    a notification on the Mac's screen fails, with a failure in unittest's words for `tests` (its class; else name)
    saying what (screen())."""
    folder = tempfile.mkdtemp(prefix=name + "-")
    home = os.path.join(folder, "home")
    os.mkdir(home)
    notices, shown = os.path.join(folder, NOTICES), os.path.join(folder, SHOWN)
    env = dict(os.environ, TMPDIR=folder, HOME=home, PR_WATCH_NOTIFIER_LOG=notices, PR_WATCH_NO_SYSTEM_NOTIFIER="1",
               TEST_SCREEN_LOG=shown, PATH=NO_SCREEN + os.pathsep + os.environ.get("PATH", ""))
    done = subprocess.run([sys.executable, "-W", "ignore::ResourceWarning", *args], cwd=REPO, text=True, env=env,
                          stdin=subprocess.DEVNULL, **how)
    said = screen(shown, tests or name)
    if said:
        done.returncode = done.returncode or 1
        done.stdout = (done.stdout or "") + said
    if os.path.exists(notices):
        os.remove(notices)
    for empty in (home, folder):
        try:
            os.rmdir(empty)
        except OSError:
            break
    return done


def screen(shown, tests):
    """What a job tried to show on the Mac's screen (tests/noscreen recorded each call in `shown`), as a failure of
    `tests` in unittest's words, so the runner's failed-tests.py names it; "" when nothing. Removes the record."""
    if not os.path.exists(shown):
        return ""
    with open(shown, errors="replace") as source:
        lines = [line.strip() for line in source if line.strip()]
    os.remove(shown)
    calls = []
    for line in lines:
        try:
            calls.append(" ".join(json.loads(line)))
        except ValueError:                             # a line cut short (the job was stopped while it wrote)
            calls.append(line)
    return ("=" * 70 + f"\nFAIL: notifications ({tests})\n" + "-" * 70 + "\nTraceback (most recent call last):\n"
            "  tests/noscreen refused it: a test may not show a notification on the Mac's screen\n"
            + "".join(f"AssertionError: a test would have shown a notification on the Mac's screen: {call}\n"
                      for call in calls))


def run(job, index):
    """Runs one job; returns (output, exit code, seconds)."""
    label, ids = job
    name = f"{index + 1:02d}-" + label.replace(" ", "-").replace("/", "-of-")      # 05-test_server.Changes-2-of-8
    started = time.time()
    done = isolated(name, [TIMED, "-v", *ids], tests=ids[0].rsplit(".", 1)[0], stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT)
    return done.stdout, done.returncode, time.time() - started


def width(count):
    """How many of `count` jobs run at once: TEST_JOBS, by default the CPU count minus one."""
    try:
        wanted = int(os.environ.get("TEST_JOBS") or max(1, (os.cpu_count() or 2) - 1))
    except ValueError:
        sys.exit(f"TEST_JOBS must be a number: {os.environ['TEST_JOBS']}")
    return max(1, min(wanted, count))


def main(names):
    signal.signal(signal.SIGTERM, signal.default_int_handler)       # as Ctrl-C
    started = time.time()
    listed = isolated("00-listing", [__file__, "--list", *names], capture_output=True)
    if listed.returncode != 0:
        print(listed.stdout + listed.stderr + "the tests could not be listed\n" + total([(0, {"errors": 1}, False)], 0))
        return 1
    jobs = plan([json.loads(line) for line in listed.stdout.splitlines()])
    at_once = width(len(jobs))
    print(f"{len(jobs)} jobs, {at_once} at a time", flush=True)
    results, failed = [], []
    pool = ThreadPoolExecutor(max_workers=at_once)
    try:
        futures = [pool.submit(run, job, index) for index, job in enumerate(jobs)]
        for (label, ids), future in zip(jobs, futures):
            output, code, seconds = future.result()
            tests, numbers, ok = counts(output)
            ok = ok and code == 0
            results.append((tests, numbers, ok))
            head = f"-- {label} · {len(ids)} test{'' if len(ids) == 1 else 's'} · {seconds:.1f} s"
            if ok:
                cut = output.rfind(TRAILER)
                print(head + "\n" + (output[:cut] if cut >= 0 else output).rstrip("\n"), flush=True)
            else:
                print(f"{head} · FAILED, its output is at the end", flush=True)
                failed.append((head, output, " ".join(name.removeprefix("tests.") for name in ids)))
    except KeyboardInterrupt:
        pool.shutdown(cancel_futures=True)                          # the running jobs close their sandboxes first
        return 130
    pool.shutdown()
    for head, output, names in failed:
        print(f"\n== failed: {head[3:]}\n   alone: tests/run.sh {names}\n{output}", end="")
    print(f"\n== all {len(jobs)} jobs\n{total(results, time.time() - started)}")
    return 0 if all(ok for _, _, ok in results) else 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["--list"]:
        listing(sys.argv[2:])
    else:
        sys.exit(main(sys.argv[1:]))
