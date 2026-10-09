"""Claude Code's own session list (bin/health/sessionlist.py): which sessions run now, busy or idle, from
~/.claude/sessions/<pid>.json; the one pr-watch tells about your PR's findings is found there (bin/devsession.py). No
install: temporary folders, the list's files written here. Seconds."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from health import sessionlist  # noqa: E402


def dead_pid():
    done = subprocess.Popen(["true"])
    done.wait()
    return done.pid


class Sessions(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.list = os.path.join(self.tmp, "sessions")
        os.makedirs(self.list)
        kept, sessionlist.FOLDER = sessionlist.FOLDER, self.list
        self.addCleanup(setattr, sessionlist, "FOLDER", kept)
        self.sleeper = subprocess.Popen(["sleep", "60"])
        self.addCleanup(self.sleeper.kill)

    def session(self, pid, name, status, cwd="/r", session=None, tmux=None, **more):
        data = dict({"pid": pid, "sessionId": session or f"id-{name}", "cwd": cwd, "name": name, "status": status,
                     "kind": "interactive"}, **({"tmux": tmux} if tmux else {}), **more)
        with open(os.path.join(self.list, f"{pid}.json"), "w") as out:
            json.dump(data, out)

    def by_name(self):
        return {one["name"]: one for one in sessionlist.sessions()}

    def test_a_busy_an_idle_and_a_dead_session_and_one_pr_watch_started(self):
        self.session(self.sleeper.pid, "API-12", "busy")
        self.session(os.getpid(), "API-7", "idle")
        self.session(dead_pid(), "API-3", "idle")                                       # its pid is dead
        self.session(os.getppid(), "private review api #200", "busy", tmux="pr-watch-api-200:@2.%2")
        shown = self.by_name()
        self.assertEqual(sorted(shown), ["API-12", "API-7", "private review api #200"], "the dead one ended")
        self.assertEqual((shown["API-12"]["busy"], shown["API-7"]["busy"]), (True, False))
        self.assertTrue(shown["private review api #200"]["pr_watch"], "pr-watch's own: never told your findings")
        self.assertFalse(shown["API-12"]["pr_watch"])

    def test_a_pid_now_another_process_is_a_session_that_ended(self):
        start = subprocess.run(["ps", "-o", "lstart=", "-p", str(self.sleeper.pid)], capture_output=True, text=True,
                               env=dict(os.environ, LC_ALL="C")).stdout.strip()
        moved = (sessionlist.moment(start) - timedelta(hours=3)).strftime("%a %b %d %H:%M:%S %Y")   # another time zone
        self.session(self.sleeper.pid, "API-12", "busy", procStart=moved)
        self.assertIn("API-12", self.by_name(), "the same start, written in UTC")
        self.session(self.sleeper.pid, "API-12", "busy", procStart="Mon Jan  1 00:00:07 2024")
        self.assertNotIn("API-12", self.by_name())

    def test_two_processes_of_one_session_are_one_row_the_one_updated_last(self):
        """A resumed session runs in a new process while its old window still runs: two files, one session id. Seen
        2026-10-08: the old one still named "API-12" was read last and hid the session renamed in the new one, so
        nothing reached it. The row is the one updated last, whichever file is read last."""
        old, new = sorted((self.sleeper.pid, os.getpid()), key=str, reverse=True)      # the old one is read last
        self.session(old, "A", "idle", session="id-1", startedAt=3000, updatedAt=4000)
        self.session(new, "B", "busy", session="id-1", startedAt=1000, updatedAt=9000)
        self.assertEqual([(one["name"], one["pid"]) for one in sessionlist.sessions()], [("B", new)],
                         "updated last, though started first")
        self.assertEqual(sessionlist.newest("id-1", sessionlist.sessions())["pid"], new)
        self.session(old, "A", "idle", session="id-1", startedAt=1000)
        self.session(new, "B", "busy", session="id-1", startedAt=3000)
        self.assertEqual([one["name"] for one in sessionlist.sessions()], ["B"], "no updatedAt: the one started last")

    def test_no_session_list_is_none_and_a_broken_file_is_skipped(self):
        with open(os.path.join(self.list, "1.json"), "w") as out:
            out.write("{not json")
        self.session("12", "API-9", "busy")                                             # a pid that is no number
        self.session(self.sleeper.pid, "API-12", "idle")
        self.assertEqual(sorted(self.by_name()), ["API-12"])
        shutil.rmtree(self.list)
        self.assertIsNone(sessionlist.sessions())


if __name__ == "__main__":
    unittest.main()
