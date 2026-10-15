"""runner/endsession.py: End and Clean up on the dev board's Sessions card end a pid only while it is still that
session (a claude process runs by it, its record names that session id, the process started no later than the
record). Real `sleep` processes named claude stand in for the sessions; the records sit in a temp CLAUDE_CONFIG_DIR.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_endsession.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "endsession.py")
sys.path.insert(0, os.path.dirname(SCRIPT))
import endsession as E  # noqa: E402


class EndSession(unittest.TestCase):
    def setUp(self):
        self.cfg = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.cfg, "sessions"))
        self.procs = []

    def tearDown(self):
        for p in self.procs:
            if p.poll() is None:
                p.kill()
            p.wait()
        shutil.rmtree(self.cfg)

    def session(self, sid, started_ago=0, name="claude"):
        """A running process named <name> with a record naming <sid>, the record started <started_ago> seconds ago."""
        p = subprocess.Popen([name, "60"], executable=shutil.which("sleep"))
        self.procs.append(p)
        with open(os.path.join(self.cfg, "sessions", str(p.pid) + ".json"), "w") as f:
            json.dump({"pid": p.pid, "sessionId": sid, "startedAt": int((time.time() - started_ago) * 1000)}, f)
        return p

    def run_it(self, *args):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.cfg)
        return subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True, env=env)

    def ended(self, p):
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            return False
        return True

    def test_a_session_still_its_own_is_ended(self):
        p = self.session("s1")
        out = self.run_it(str(p.pid), "s1")
        self.assertEqual((out.returncode, out.stdout), (0, "ended %d\n" % p.pid))
        self.assertTrue(self.ended(p))

    def test_a_record_that_names_another_session_ends_nothing(self):
        p = self.session("s2")
        out = self.run_it(str(p.pid), "s1")
        self.assertEqual((out.returncode, out.stdout), (0, "gone %d\n" % p.pid))
        self.assertIsNone(p.poll())

    def test_a_pid_that_started_after_its_record_is_another_program_and_is_never_ended(self):
        p = self.session("s1", started_ago=600)          # the record is 10 min older than this process
        out = self.run_it(str(p.pid), "s1")
        self.assertEqual(out.stdout, "gone %d\n" % p.pid)
        self.assertIsNone(p.poll())

    def test_a_pid_with_no_record_or_no_process_ends_nothing(self):
        p = self.session("s1")
        os.remove(os.path.join(self.cfg, "sessions", str(p.pid) + ".json"))
        self.assertEqual(self.run_it(str(p.pid), "s1").stdout, "gone %d\n" % p.pid)
        self.assertIsNone(p.poll())
        q = self.session("s3")
        q.kill()
        q.wait()
        self.assertEqual(self.run_it(str(q.pid), "s3").stdout, "gone %d\n" % q.pid)

    def test_a_pid_another_program_holds_is_never_ended_nor_a_record_with_no_start(self):
        p = self.session("s1", name="vim")
        self.assertEqual(self.run_it(str(p.pid), "s1").stdout, "gone %d\n" % p.pid)
        q = self.session("s2")
        with open(os.path.join(self.cfg, "sessions", str(q.pid) + ".json"), "w") as f:
            json.dump({"pid": q.pid, "sessionId": "s2"}, f)
        self.assertEqual(self.run_it(str(q.pid), "s2").stdout, "gone %d\n" % q.pid)
        self.assertEqual([p.poll(), q.poll()], [None, None])

    def test_clean_up_ends_each_pair_on_its_own_line(self):
        a, b = self.session("a"), self.session("b")
        out = self.run_it(str(a.pid), "a", str(b.pid), "other")
        self.assertEqual(out.stdout, "ended %d\ngone %d\n" % (a.pid, b.pid))
        self.assertTrue(self.ended(a))
        self.assertIsNone(b.poll())

    def test_no_pair_or_half_a_pair_says_how_to_call_it(self):
        self.assertEqual(self.run_it().returncode, 2)
        self.assertEqual(self.run_it("1").returncode, 2)

    def test_ps_elapsed_times_in_seconds(self):
        self.assertEqual([E.seconds(t) for t in ("00:05", "01:02:03", "2-00:00:10", "x", "5")],
                         [5, 3723, 172810, None, None])


if __name__ == "__main__":
    unittest.main()
