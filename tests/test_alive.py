"""bin/core/alive.py: is a process running, by DECISIONS' live rule (2026-10-10): ps shows it, its start is the one
kept, it is not on its way out; ps failing is unknown, never a silent yes or no. Real child processes. Seconds."""
import os
import subprocess
import sys
import time
import unittest
from datetime import datetime, timedelta
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import alive  # noqa: E402

FORMAT = "%a %b %d %H:%M:%S %Y"


def start_of(pid):
    """A process's start as ps says it in the C locale."""
    shown = subprocess.run(["ps", "-o", "lstart=", "-p", str(pid)], capture_output=True, text=True,
                           env=dict(os.environ, LC_ALL="C"))
    return " ".join(shown.stdout.split())


def shifted(text, **by):
    return (datetime.strptime(text, FORMAT) + timedelta(**by)).strftime(FORMAT)


class Alive(unittest.TestCase):

    def child(self, *command):
        one = subprocess.Popen(command or ["sleep", "30"])
        self.addCleanup(lambda: (one.kill(), one.wait()))
        return one

    def test_a_live_process_is_alive(self):
        one = self.child()
        self.assertIs(alive.alive_pid(one.pid, start_of(one.pid)), True)
        self.assertIs(alive.alive({"pid": one.pid, "procStart": start_of(one.pid)}), True)
        self.assertIs(alive.alive_pid(one.pid), True, "no start kept: any start")

    def test_a_zombie_is_not(self):
        one = self.child("true")
        for _ in range(100):                           # it ended, nobody waits for it: a zombie
            if "Z" in subprocess.run(["ps", "-o", "stat=", "-p", str(one.pid)], capture_output=True,
                                     text=True).stdout:
                break
            time.sleep(0.05)
        self.assertIs(alive.alive_pid(one.pid), False)

    def test_an_exiting_process_is_not(self):
        one = self.child()
        text = f"{one.pid} {start_of(one.pid)} ?Es\n"
        done = subprocess.CompletedProcess([], 0, text, "")
        with mock.patch.object(alive.commands, "outside", return_value=done):
            self.assertIs(alive.alive_pid(one.pid), False)

    def test_a_reused_pid_with_another_start_is_not(self):
        one = self.child()
        kept = start_of(one.pid)
        self.assertIs(alive.alive_pid(one.pid, shifted(kept, minutes=7)), False)
        self.assertIs(alive.alive_pid(one.pid, shifted(kept, hours=3)), True, "another time zone: the same start")

    def test_another_users_process_runs(self):
        self.assertIs(alive.alive_pid(1), True)

    def test_a_pid_that_is_none_or_not_a_number_is_not(self):
        self.assertEqual(alive.alive_pids({None: None, "x": None}), {None: False, "x": False})
        self.assertIs(alive.alive({"pid": None}), False)

    def test_ps_failing_is_unknown(self):
        one = self.child()
        gone = subprocess.Popen(["true"])
        gone.wait()
        failed = subprocess.CompletedProcess([], 124, "", "ps: no answer in 5 s")
        with mock.patch.object(alive.commands, "outside", return_value=failed):
            self.assertIsNone(alive.alive_pid(one.pid))
            self.assertIs(alive.alive_pid(gone.pid), False, "kill -0 knows a pid that is gone")

    def test_many_pids_one_ps_call(self):
        kids = [self.child() for _ in range(3)]
        with mock.patch.object(alive.commands, "outside", wraps=alive.commands.outside) as spy:
            found = alive.alive_pids({one.pid: None for one in kids})
        self.assertEqual(found, {one.pid: True for one in kids})
        self.assertEqual(spy.call_count, 1)


if __name__ == "__main__":
    unittest.main()
