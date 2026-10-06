"""Claude Code's own session list (bin/presence.py): which sessions run now, busy or idle, from
~/.claude/sessions/<pid>.json; the one pr-watch tells about your PR's findings is found there (bin/devsession.py). No
sandbox: temporary folders, the list's files written here."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import timedelta

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import presence  # noqa: E402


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
        kept, presence.FOLDER = presence.FOLDER, self.list
        self.addCleanup(setattr, presence, "FOLDER", kept)
        self.sleeper = subprocess.Popen(["sleep", "60"])
        self.addCleanup(self.sleeper.kill)

    def session(self, pid, name, status, cwd="/r", session=None, tmux=None, **more):
        data = dict({"pid": pid, "sessionId": session or f"id-{name}", "cwd": cwd, "name": name, "status": status,
                     "kind": "interactive"}, **({"tmux": tmux} if tmux else {}), **more)
        with open(os.path.join(self.list, f"{pid}.json"), "w") as out:
            json.dump(data, out)

    def by_name(self):
        return {one["name"]: one for one in presence.sessions()}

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
        self.assertEqual(background.PREFIX, presence.TMUX_PREFIX, "pr-watch's own sessions are told by that prefix")

    def test_a_pid_now_another_process_is_a_session_that_ended(self):
        start = subprocess.run(["ps", "-o", "lstart=", "-p", str(self.sleeper.pid)], capture_output=True, text=True,
                               env=dict(os.environ, LC_ALL="C")).stdout.strip()
        moved = (presence.moment(start) - timedelta(hours=3)).strftime("%a %b %d %H:%M:%S %Y")   # another time zone
        self.session(self.sleeper.pid, "API-12", "busy", procStart=moved)
        self.assertIn("API-12", self.by_name(), "the same start, written in UTC")
        self.session(self.sleeper.pid, "API-12", "busy", procStart="Mon Jan  1 00:00:07 2024")
        self.assertNotIn("API-12", self.by_name())

    def test_no_session_list_is_none_and_a_broken_file_is_skipped(self):
        with open(os.path.join(self.list, "1.json"), "w") as out:
            out.write("{not json")
        self.session("12", "API-9", "busy")                                             # a pid that is no number
        self.session(self.sleeper.pid, "API-12", "idle")
        self.assertEqual(sorted(self.by_name()), ["API-12"])
        shutil.rmtree(self.list)
        self.assertIsNone(presence.sessions())


if __name__ == "__main__":
    unittest.main()
