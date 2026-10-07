"""After an update the dashboard server is told to restart on the new code (bin/updaterestart.py): only this install's
server that still runs, only when it runs other code, never the process that updates. The signal and the process list
are given; no server started (tests/test_update.py starts real ones)."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import prwatch  # noqa: E402
import updaterestart  # noqa: E402

REPO = "/Applications/PR Watch.app/Contents/Resources/pr-watch"
PID = 4242
SERVER = f"/usr/bin/python3 {REPO}/dashboard/server.py"


class TellDashboard(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state)
        kill = mock.patch.object(updaterestart.os, "kill")
        self.kill = kill.start()
        self.addCleanup(kill.stop)
        self.running = {PID: SERVER}
        processes = mock.patch.object(prwatch, "processes", side_effect=lambda: self.running)
        processes.start()
        self.addCleanup(processes.stop)

    def runs(self, pid=PID, code="v1.0.0", repo=REPO):
        """The run file of a dashboard server, and its pid in this install's .dashboard-pids."""
        with open(os.path.join(self.state, updaterestart.RUN_FILE), "w") as out:
            json.dump({"pid": pid, "port": 50000, "repo": repo, "code": code}, out)
        os.makedirs(os.path.join(self.state, prwatch.DASHBOARDS), exist_ok=True)
        open(os.path.join(self.state, prwatch.DASHBOARDS, str(pid)), "w").close()

    def tell(self, code="v1.1.0"):
        return updaterestart.tell_dashboard(self.state, code, repo=REPO)

    def test_a_server_on_older_code_is_told(self):
        self.runs()
        self.assertEqual(self.tell(), PID)
        self.kill.assert_called_once_with(PID, updaterestart.SIGNAL)

    def test_a_server_on_the_new_code_or_on_none_is_left_alone(self):
        for code in ("v1.1.0", None):
            self.runs(code=code)
            self.assertIsNone(self.tell())
        self.kill.assert_not_called()

    def test_another_copys_server_is_left_alone(self):
        self.runs(repo="/somewhere/else/pr-watch")
        self.assertIsNone(self.tell())
        self.kill.assert_not_called()

    def test_a_pid_a_crashed_server_left_is_never_signalled(self):
        """After a kill -9 or a power loss both files stay; that pid may be another program now, which SIGUSR1 ends."""
        self.runs()
        for now in ({}, {PID: "/Applications/Some Editor.app/Contents/MacOS/editor"}):
            self.running = now
            self.assertIsNone(self.tell())
        self.kill.assert_not_called()

    def test_the_server_that_runs_the_update_restarts_by_itself(self):
        """Update now: the update runs in the server, which restarts once it answered the page."""
        self.runs(pid=os.getpid())
        self.running = {os.getpid(): SERVER}
        self.assertIsNone(self.tell())
        self.kill.assert_not_called()

    def test_no_run_file_or_one_that_does_not_read_tells_nobody(self):
        self.assertIsNone(self.tell())
        with open(os.path.join(self.state, updaterestart.RUN_FILE), "w") as out:
            out.write("{not json")
        self.assertIsNone(self.tell())
        self.kill.assert_not_called()

    def test_a_server_gone_meanwhile_is_no_failure(self):
        self.runs()
        self.kill.side_effect = ProcessLookupError()
        self.assertIsNone(self.tell())


class AfterUpdate(unittest.TestCase):

    def test_only_an_update_that_swapped_the_code_tells_and_its_answer_passes_on(self):
        told = []
        with mock.patch.object(updaterestart, "tell_dashboard", side_effect=lambda *args: told.append(args)):
            for result in ({"ok": True, "updated": False}, {"ok": False, "retry": True}):
                self.assertIs(updaterestart.after_update("/state", result, lambda: "v1.1.0"), result)
            self.assertEqual(told, [])
            swapped = {"ok": False, "updated": True}       # its re-apply failed: the code is swapped all the same
            self.assertIs(updaterestart.after_update("/state", swapped, lambda: "v1.1.0"), swapped)
        self.assertEqual(told, [("/state", "v1.1.0")])

    def test_code_that_cannot_be_told_is_no_failure(self):
        def broken():
            raise RuntimeError("git rev-parse: not a git repository")
        result = {"ok": True, "updated": True}
        self.assertIs(updaterestart.after_update("/state", result, broken), result)


if __name__ == "__main__":
    unittest.main()
