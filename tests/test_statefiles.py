"""Every state file is written through core/files (a unique temporary name per write, one lock per file), never by a
writer's own `.tmp` + rename or flock. Two writers of one file at once both land. Seconds."""
import datetime
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import follow  # noqa: E402
from core import files  # noqa: E402
import prwatch  # noqa: E402
from reviews import folders, stepsfile  # noqa: E402

OWN_WRITE = re.compile(r"\.tmp\b|\bflock\b|os\.replace|os\.rename")
WRITERS = {"bin/watch-prs.py": OWN_WRITE, "bin/follow.py": OWN_WRITE, "bin/reviews/folders.py": OWN_WRITE,
           "bin/reviews/stepsfile.py": OWN_WRITE,
           "bin/prwatch.py": re.compile(r"\bflock\b")}      # its support bundle is a zip, not a state file
ROUNDS = 40


def at_once(*jobs):
    """Runs each job in its own thread, ROUNDS times over, all started together; returns the errors they raised."""
    errors, start = [], threading.Barrier(len(jobs))

    def run(job):
        start.wait()
        for round_ in range(ROUNDS):
            try:
                job(round_)
            except Exception as failure:               # noqa: BLE001  (the test names it)
                errors.append(repr(failure))
    threads = [threading.Thread(target=run, args=(job,)) for job in jobs]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return errors


class Folder(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def path(self, name):
        return os.path.join(self.tmp, name)


class Locks(Folder):

    def in_thread(self, job):
        """Runs job on a thread of its own (a lock that waits for itself would hang the test): True when it ended."""
        thread = threading.Thread(target=job, daemon=True)
        thread.start()
        thread.join(5)
        return not thread.is_alive()

    def test_a_nested_lock_in_one_thread_returns(self):
        path, seen = self.path("state.json"), []

        def job():
            with files.locked(path):
                with files.locked(path):
                    pass
                seen.append(files.taken(path + ".lock"))   # the outer lock still holds after the inner ends
        self.assertTrue(self.in_thread(job))
        self.assertEqual(seen, [True])
        self.assertFalse(files.taken(path + ".lock"))

    def test_another_process_holding_the_lock_makes_it_give_up_naming_it(self):
        path, caught = self.path("state.json"), []
        code = ("import sys, time\nsys.path.insert(0, sys.argv[1])\nfrom core import files\n"
                "with files.locked(sys.argv[2]):\n    print('held', flush=True)\n    time.sleep(30)\n")
        proc = subprocess.Popen([sys.executable, "-c", code, os.path.join(REPO, "bin"), path],
                                stdout=subprocess.PIPE, text=True)
        self.addCleanup(proc.wait)
        self.addCleanup(proc.kill)
        self.assertEqual(proc.stdout.readline().strip(), "held")

        def job():
            try:
                with files.locked(path):
                    pass
            except files.LockWait as failure:
                caught.append(str(failure))
        with mock.patch.object(files, "LOCK_SECONDS", 0.5):
            self.assertTrue(self.in_thread(job))
        self.assertEqual(len(caught), 1)
        self.assertIn(f"pid {proc.pid}", caught[0])
        self.assertIn("sleep", caught[0])


class NoOwnWrite(unittest.TestCase):

    def test_the_five_writers_keep_no_tmp_rename_or_flock_of_their_own(self):
        found = []
        for name, own in WRITERS.items():
            with open(os.path.join(REPO, name), encoding="utf-8") as source:
                for number, line in enumerate(source, 1):
                    if own.search(line.split("#")[0]):
                        found.append(f"{name}:{number}: {line.strip()}")
        self.assertEqual(found, [])


class TwoWritersAtOnce(Folder):

    @staticmethod
    def watcher():
        spec = importlib.util.spec_from_file_location("watch_prs", os.path.join(REPO, "bin", "watch-prs.py"))
        watch = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(watch)
        return watch

    @staticmethod
    def locked_save(watch, path, state):
        with watch.locked(path):                       # the watcher's callers hold the lock for read, change, write
            watch.save(path, state)

    def test_the_watchers_state_file_takes_both(self):
        watch = self.watcher()
        state = self.path("state.json")
        errors = at_once(lambda n: self.locked_save(watch, state, {"a": n, "pad": "x" * 5000}),
                         lambda n: self.locked_save(watch, state, {"b": n, "pad": "y" * 5000}))
        self.assertEqual(errors, [])
        self.assertIn(watch.load(state)["pad"][0], "xy")
        self.assertEqual(os.listdir(self.tmp), ["state.json", "state.json.lock"])

    def test_a_save_under_its_callers_lock_returns(self):
        watch, state = self.watcher(), self.path("state.json")
        job = threading.Thread(target=self.locked_save, args=(watch, state, {"a": 1}), daemon=True)
        job.start()
        job.join(10)
        self.assertFalse(job.is_alive(), "save waits for the lock its caller holds")
        self.assertEqual(watch.load(state), {"a": 1})

    def test_the_followed_offsets_take_both(self):
        offsets = self.path("offsets.json")
        errors = at_once(lambda n: follow.save(offsets, {"a": n}), lambda n: follow.save(offsets, {"b": n}))
        self.assertEqual(errors, [])
        self.assertEqual(len(follow.load(offsets)), 1)
        self.assertEqual(sorted(os.listdir(self.tmp)), ["offsets.json", "offsets.json.lock"])

    def test_a_reviews_step_starts_take_both(self):
        status = self.path("status")
        errors = at_once(lambda n: stepsfile.save_starts(status, "one", {1: n}),
                         lambda n: stepsfile.save_starts(status, "two", {2: n}))
        self.assertEqual(errors, [])
        with open(status + stepsfile.SUFFIX) as saved:
            self.assertIn(json.load(saved)["log"], ("one", "two"))
        self.assertEqual(sorted(os.listdir(self.tmp)), [os.path.basename(status) + stepsfile.SUFFIX,
                                                        os.path.basename(status) + stepsfile.SUFFIX + ".lock"])

    def test_the_automatic_review_count_loses_none(self):
        config = {"state_dir": self.tmp}
        errors = at_once(lambda n: prwatch.count_auto(config), lambda n: prwatch.count_auto(config))
        self.assertEqual(errors, [])
        self.assertEqual(prwatch.count_auto(config), 2 * ROUNDS + 1)


class TrustedFolder(Folder):

    def test_the_claude_file_keeps_its_other_keys_and_its_permissions(self):
        claude = self.path(".claude.json")
        with open(claude, "w") as out:
            json.dump({"theme": "dark"}, out)
        os.chmod(claude, 0o600)
        top = mock.Mock()
        top.clock.return_value = datetime.datetime(2026, 10, 29, 10, 0, 0)
        with mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.tmp}):
            folders.trust(top, {"state_dir": self.path("state")}, self.path("copy"))
        with open(claude) as saved:
            data = json.load(saved)
        self.assertEqual(data["theme"], "dark")
        self.assertTrue(data["projects"][os.path.realpath(self.path("copy"))]["hasTrustDialogAccepted"])
        self.assertEqual(os.stat(claude).st_mode & 0o777, 0o600)
        self.assertEqual(sorted(name for name in os.listdir(self.tmp) if name.endswith(".tmp")), [])


if __name__ == "__main__":
    unittest.main()
