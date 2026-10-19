"""devboard/check.sh: the type check runs with the board's checks; tsc is updated once a day when online, before the
checks and never during one; a failed type check names the TypeScript version; the runner's parts in TypeScript are
tested by node's test runner; a test part that leaves a process or a folder in its temp folder fails the run, and the
process is stopped. Runs a copy of check.sh in a temp folder with made-up npm, tsc, claude and node first on PATH, which
log each call: nothing real is installed or run.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_*.py'
"""
import os
import re
import shutil
import signal
import subprocess
import time
import unittest

import cleanup

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK = os.path.join(os.path.dirname(HERE), "check.sh")

# npm: "view" says LATEST (or fails offline), "install" makes tsc that version; tsc: its version, or a type error
FAKE = {
    "npm": """#!/bin/bash
echo "npm $*" >> "$CALLS"
case "$1" in
  view) [ -n "${OFFLINE:-}" ] && exit 1; echo "$LATEST" ;;
  install) echo "${3#typescript@}" > "$BIN/version" ;;
esac
""",
    "tsc": """#!/bin/bash
echo "tsc $*" >> "$CALLS"
[ "$1" = --version ] && { echo "Version $(cat "$BIN/version")"; exit 0; }
[ -n "${TYPE_ERROR:-}" ] && { echo "hooks/x.ts(1,1): error TS2322: no"; exit 1; }
exit 0
""",
    "claude": """#!/bin/bash
echo "claude $*" >> "$CALLS"
""",
    "node": """#!/bin/bash
[ "$1" = -p ] && { echo strip; exit 0; }      # it runs .ts files (runner/ts.sh find_node asks)
echo "node $*" >> "$CALLS"
if [ -n "${LEAVE:-}" ]; then                  # a runner test that leaves two processes going, as a loop would
  (cd "$TMPDIR" && exec sleep 60) >/dev/null 2>&1 &                                         # found by its folder
  echo $! >> "$LEAVE"
  /usr/bin/python3 -c 'import time; time.sleep(60)' "$TMPDIR/loop" >/dev/null 2>&1 &         # by its command
  echo $! >> "$LEAVE"
fi
[ -z "${RUNNER_FAILS:-}" ]
""",
}


class Check(unittest.TestCase):
    def setUp(self):
        top = cleanup.temp_folder(self)                       # the repo; the tools are its dev/
        self.root = os.path.join(top, "dev")
        os.makedirs(os.path.join(top, "tests"))
        with open(os.path.join(top, "tests", "strings.sh"), "w") as f:      # the strings check, made up
            f.write("#!/bin/sh\nexit 0\n")
        os.chmod(os.path.join(top, "tests", "strings.sh"), 0o755)
        os.makedirs(os.path.join(self.root, "devboard", "tests"))
        os.makedirs(os.path.join(self.root, "state"))
        shutil.copy(CHECK, os.path.join(self.root, "devboard", "check.sh"))
        shutil.copy(os.path.join(os.path.dirname(CHECK), "leftovers.sh"), os.path.join(self.root, "devboard"))
        os.makedirs(os.path.join(self.root, "runner", "ts", "tests"))
        shutil.copy(os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "ts.sh"), os.path.join(self.root, "runner"))
        self.runner_test = os.path.join(self.root, "runner", "ts", "tests", "a.test.mjs")
        open(self.runner_test, "w").close()
        self.bin = os.path.join(self.root, "bin")
        os.makedirs(self.bin)
        for name, text in FAKE.items():
            path = os.path.join(self.bin, name)
            with open(path, "w") as f:
                f.write(text)
            os.chmod(path, 0o755)
        with open(os.path.join(self.bin, "version"), "w") as f:
            f.write("7.0.2\n")
        self.calls = os.path.join(self.root, "calls.log")
        self.mark = os.path.join(self.root, "state", ".tsc-updated")

    def run_check(self, *args, **env):
        e = {**os.environ, "PATH": self.bin + ":" + os.environ["PATH"], "BIN": self.bin, "CALLS": self.calls, "LATEST": "7.0.2", **env}
        r = subprocess.run(["/bin/bash", os.path.join(self.root, "devboard", "check.sh"), *args], capture_output=True, text=True, env=e)
        if not os.path.exists(self.calls):
            return r, []
        with open(self.calls) as f:
            return r, f.read().splitlines()

    def test_a_newer_release_is_installed_before_the_checks_once_a_day(self):
        r, calls = self.run_check("types", LATEST="7.1.0")
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("tsc updated: 7.0.2 -> 7.1.0", r.stdout)
        installed = calls.index("npm install -g typescript@7.1.0 --silent")
        self.assertLess(installed, calls.index("tsc -p " + os.path.join(self.root, "devboard") + " --noEmit"))
        self.assertTrue(os.path.exists(self.mark))
        self.assertIn("ALL BOARD CHECKS PASSED (TypeScript 7.1.0)", r.stdout)
        os.remove(self.calls)
        _, calls = self.run_check("types", LATEST="7.2.0")             # the same day: no look at npm
        self.assertFalse([c for c in calls if c.startswith("npm")])

    def test_a_day_later_it_looks_again_and_the_same_version_installs_nothing(self):
        open(self.mark, "w").close()
        old = time.time() - 2 * 86400
        os.utime(self.mark, (old, old))
        _, calls = self.run_check("types")
        self.assertIn("npm view typescript version --fetch-timeout=10000 --fetch-retries=0", calls)
        self.assertFalse([c for c in calls if c.startswith("npm install")])
        self.assertGreater(os.path.getmtime(self.mark), old + 86400)

    def test_offline_nothing_is_fetched_the_checks_run_and_the_next_run_tries_again(self):
        r, calls = self.run_check("types", OFFLINE="1")
        self.assertEqual(r.returncode, 0)
        self.assertFalse([c for c in calls if c.startswith("npm install")])
        self.assertFalse(os.path.exists(self.mark))
        self.assertTrue([c for c in calls if c.startswith("tsc -p")])

    def test_a_failed_type_check_names_the_typescript_version_and_fails_the_run(self):
        r, _ = self.run_check("--no-update", "types", TYPE_ERROR="1")
        self.assertEqual(r.returncode, 1)
        self.assertIn("FAIL  types (TypeScript 7.0.2)", r.stdout)
        self.assertIn("error TS2322", r.stdout)
        self.assertIn("FAILED: types", r.stdout)

    def test_all_five_run_unless_some_are_named_and_no_update_never_looks(self):
        r, calls = self.run_check("--no-update")
        self.assertFalse([c for c in calls if c.startswith("npm")])
        board = os.path.join(self.root, "devboard")
        self.assertEqual([c for c in calls if not c.startswith("tsc --version")],
                         ["claude plugin test " + board, "tsc -p " + board + " --noEmit", "claude plugin validate " + board,
                          "node --no-warnings --test " + self.runner_test])
        self.assertIn("ok    readers", r.stdout)                         # an empty tests folder: nothing to fail
        os.remove(self.calls)
        _, calls = self.run_check("--no-update", "runner")
        self.assertEqual([c for c in calls if not c.startswith("tsc --version")], ["node --no-warnings --test " + self.runner_test])

    def test_a_failed_runner_test_fails_the_run(self):
        r, _ = self.run_check("--no-update", "runner", RUNNER_FAILS="1")
        self.assertEqual(r.returncode, 1)
        self.assertIn("FAIL  runner", r.stdout)
        self.assertIn("FAILED: runner", r.stdout)


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


class LeftBehind(Check):
    """Item: six runner loops from test_testsjob's world ran on for hours after their test run, and $TMPDIR held
    10,837 tmp* folders (test_errorwatch left 27 a run)."""

    def setUp(self):
        super().setUp()
        self.tmp = os.path.realpath(cleanup.temp_folder(self))   # the run's TMPDIR: empty again after it

    def test_a_folder_a_test_leaves_fails_the_run_named_with_what_is_in_it(self):
        with open(os.path.join(self.root, "devboard", "tests", "test_leaves.py"), "w") as f:
            f.write("import os, tempfile, unittest\n\n\nclass Leaves(unittest.TestCase):\n    def test_leaves(self):\n"
                    "        open(os.path.join(tempfile.mkdtemp(prefix='left-'), 'state.json'), 'w').close()\n")
        r, _ = self.run_check("--no-update", "readers", TMPDIR=self.tmp)
        self.assertEqual(r.returncode, 1, r.stdout)
        self.assertIn("ok    readers", r.stdout)                                  # the tests themselves passed
        self.assertIn("FAIL  readers left behind", r.stdout)
        self.assertRegex(r.stdout, r"\n      left in its temp folder: left-\w+ \(state\.json\)\n")
        self.assertIn("FAILED: readers-left-behind", r.stdout)
        self.assertEqual(os.listdir(self.tmp), [])                                # deleted all the same

    def test_a_process_a_test_leaves_fails_the_run_and_is_stopped(self):
        pids = os.path.join(self.root, "left.pids")
        self.addCleanup(lambda: os.path.exists(pids) and [os.kill(p, signal.SIGKILL) for p in self.pids(pids) if alive(p)])
        r, _ = self.run_check("--no-update", "runner", TMPDIR=self.tmp, LEAVE=pids)
        self.assertEqual(r.returncode, 1, r.stdout)
        self.assertIn("FAIL  runner left behind", r.stdout)
        self.assertIn("      a process, stopped now: sleep 60\n", r.stdout)                       # it works in the folder
        self.assertRegex(r.stdout, r"a process, stopped now: (Python|python3) -c import time; time\.sleep\(60\) "
                         + re.escape(self.tmp) + r"/devboard-check\.\w+/runner/loop\n")     # its command names it
        self.assertIn("FAILED: runner-left-behind", r.stdout)
        self.assertEqual([p for p in self.pids(pids) if alive(p)], [])
        self.assertEqual(os.listdir(self.tmp), [])

    def test_a_run_that_leaves_nothing_passes_with_no_folder_of_its_own_left(self):
        r, _ = self.run_check("--no-update", TMPDIR=self.tmp)
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("left behind", r.stdout)
        self.assertEqual(os.listdir(self.tmp), [])

    def test_node_s_compile_cache_left_in_the_temp_folder_passes(self):
        with open(os.path.join(self.root, "devboard", "tests", "test_leaves.py"), "w") as f:
            f.write("import os, tempfile, unittest\n\n\nclass Leaves(unittest.TestCase):\n    def test_leaves(self):\n"
                    "        d = os.path.join(tempfile.gettempdir(), 'node-compile-cache')\n"
                    "        os.makedirs(d)\n        open(os.path.join(d, 'x'), 'w').close()\n")
        r, _ = self.run_check("--no-update", "readers", TMPDIR=self.tmp)
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("ok    readers", r.stdout)
        self.assertNotIn("left behind", r.stdout)
        self.assertEqual(os.listdir(self.tmp), [])

    @staticmethod
    def pids(path):
        with open(path) as f:
            return [int(p) for p in f.read().split()]


class OwnTypes(Check):
    """Item: a clone has no .claude-plugin/types (the engine writes them on load), so the type check fails on Linux."""

    def setUp(self):
        super().setUp()
        self.own = os.path.join(self.root, "devboard", "plugin-types")
        os.makedirs(os.path.join(self.own, "claude-code"))
        with open(os.path.join(self.own, "tsconfig.json"), "w") as f:
            f.write("{}\n")
        with open(os.path.join(self.own, "claude-code", "index.d.ts"), "w") as f:
            f.write("// Written by Claude Code 2.1.296.\n")
        self.types = os.path.join(self.root, "devboard", ".claude-plugin", "types")

    def test_a_clone_with_no_types_gets_the_repos_copy_and_says_so(self):
        r, calls = self.run_check("--no-update", "types")
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertTrue(os.path.exists(os.path.join(self.types, "claude-code", "index.d.ts")))
        with open(os.path.join(self.types, ".gitignore")) as f:
            self.assertEqual(f.read(), "*\n")
        self.assertIn("types: none from Claude Code here; the repo's copy, from Claude Code 2.1.296", r.stdout)
        self.assertIn("ok    types", r.stdout)
        self.assertIn("tsc -p " + os.path.join(self.root, "devboard") + " --noEmit", calls)

    def test_types_claude_code_wrote_are_left_as_they_are(self):
        os.makedirs(self.types)
        with open(os.path.join(self.types, "tsconfig.json"), "w") as f:
            f.write("mine\n")
        r, _ = self.run_check("--no-update", "types")
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("the repo's copy", r.stdout)
        self.assertEqual(sorted(os.listdir(self.types)), ["tsconfig.json"])
        with open(os.path.join(self.types, "tsconfig.json")) as f:
            self.assertEqual(f.read(), "mine\n")


if __name__ == "__main__":
    unittest.main()
