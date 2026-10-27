"""Claude Code's own session list (bin/health/sessionlist.py): which sessions run now, busy or idle, from
~/.claude/sessions/<pid>.json; the one pr-watch tells about your PR's findings is found there (bin/devsession/devsession.py). No
install: temporary folders, the list's files written here. Seconds."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from datetime import timedelta
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from health import sessionlist  # noqa: E402
from core import alive, clock  # noqa: E402


def dead_pid():
    done = subprocess.Popen(["true"])
    done.wait()
    return done.pid


def state(pid):
    """A process's state as ps says it ("S", "Z"), "" when none runs."""
    return subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()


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

    def test_by_pr_watch_counts_its_job_windows_and_chat_but_not_mine(self):
        for tmux in ("fix-API-4950-api-200", "plan-API-4950-api", "review-api-200", "pr-watch-api-200",
                     "pr-watch+dev-api-API-4950", "pr-watch+dev-api-12", "pr-watch+chat-x"):
            self.assertTrue(sessionlist.by_pr_watch(tmux), tmux)
        for tmux in ("pr-watch+mine-API-4950", "", "team-repo-ops-77", "fix-something", "pr-watch-bugs"):
            self.assertFalse(sessionlist.by_pr_watch(tmux), tmux)
        self.session(self.sleeper.pid, "API-12", "busy", tmux="fix-API-4950-api-12:@2.%2")
        self.assertTrue(self.by_name()["API-12"]["by_pr_watch"], "the row says it")

    def test_is_review_reads_the_job_of_a_new_and_an_old_name(self):
        for tmux in ("review-api-200", "review-API-4950-api-200-2", "pr-watch-api-200", "pr-watch-api-200-reopened"):
            self.assertTrue(sessionlist.is_review(tmux), tmux)
        for tmux in ("fix-API-4950-api-200", "pr-watch+dev-api-200", "pr-watch+chat-x", "pr-watch-timer", "", None):
            self.assertFalse(sessionlist.is_review(tmux), tmux)

    def test_a_pid_now_another_process_is_a_session_that_ended(self):
        start = subprocess.run(["ps", "-o", "lstart=", "-p", str(self.sleeper.pid)], capture_output=True, text=True,
                               env=dict(os.environ, LC_ALL="C")).stdout.strip()
        moved = (alive.moment(start) - timedelta(hours=3)).strftime("%a %b %d %H:%M:%S %Y")   # another time zone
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

    def test_an_exiting_process_and_a_zombie_are_no_session(self):
        """Seen 2026-10-10: the Claude Code of a closed IntelliJ terminal tab stays exiting ("?Es", no tty) for days,
        its parent never reaps it, its socket refuses; kill -0 still answers and its start matches, so the cards named
        four such sessions "on this ticket too". On its way out, or a zombie: no session."""
        zombie = subprocess.Popen(["true"])               # ended, never waited for until the test ends: a zombie
        self.addCleanup(zombie.wait)
        deadline = time.monotonic() + 5
        while not state(zombie.pid).startswith("Z") and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertTrue(state(zombie.pid).startswith("Z"), "the zombie the test needs")
        self.session(zombie.pid, "API-3", "idle")
        self.session(self.sleeper.pid, "API-12", "idle")
        self.session(os.getpid(), "API-7", "busy")
        self.assertEqual(sorted(self.by_name()), ["API-12", "API-7"], "a zombie is no session")
        ps = alive.commands.outside

        def exiting(command, **options):                  # ps says the sleeper is exiting, as it said of those tabs
            shown = ps(command, **options)
            shown.stdout = "\n".join(line.rsplit(None, 1)[0] + " ?Es" if line.split()[:1] == [str(self.sleeper.pid)]
                                     else line for line in shown.stdout.splitlines())
            return shown
        with mock.patch.object(alive.commands, "outside", side_effect=exiting):
            self.assertEqual(sorted(self.by_name()), ["API-7"], "nor is one on its way out")
        self.assertFalse(alive.ending("S+"), "a session that runs")
        self.assertTrue(alive.ending("?Es") and alive.ending("Z") and alive.ending("ZN"))

    def test_a_name_repeated_across_folders_and_in_one_folder_says_where_and_when(self):
        """The maintainer, 2026-10-10, on cards naming one session three times and a menu offering one name twice:
        "how do I know which session to choose?". Two folders: each its folder's last part; one folder: when each
        opened too. A name of its own stays as it is."""
        more = [subprocess.Popen(["sleep", "60"]) for _ in range(2)]
        for one in more:
            self.addCleanup(one.kill)
        opened = int(time.time() * 1000) - 3600 * 1000
        self.session(self.sleeper.pid, "API-12", "idle", cwd="/work/api-2", session="id-1")
        self.session(os.getpid(), "API-12", "busy", cwd="/work/api-3/", session="id-2")
        self.session(more[0].pid, "API-7", "idle", cwd="/work/api", session="id-3", startedAt=opened)
        self.session(more[1].pid, "API-7", "idle", cwd="/work/api", session="id-4", startedAt=opened + 120000)
        self.session(os.getppid(), "WEB-3", "idle", cwd="/work/web", session="id-5")
        at = lambda millis: clock.when(sessionlist.since(millis))   # noqa: E731
        self.assertCountEqual([sessionlist.label(one) for one in sessionlist.sessions()],
                              ["API-12 · api-2", "API-12 · api-3", f"API-7 · api · opened {at(opened)}",
                               f"API-7 · api · opened {at(opened + 120000)}", "WEB-3"])
        self.assertNotEqual(at(opened), at(opened + 120000))
        self.assertEqual(sessionlist.label({"name": "", "apart": "web"}), "an unnamed session · web",
                         "two unnamed ones: each its folder too")
        self.assertEqual(sessionlist.label({"name": ""}, "a session of yours"), "a session of yours")

    def test_ps_failing_keeps_every_session_kill_finds_and_ps_finding_none_keeps_none(self):
        """ps that does not answer (exit 124) or is missing (127) leaves kill -0's word: each runs. ps that answers
        exit 1 found none of them: each ended since."""
        self.session(self.sleeper.pid, "API-12", "idle")
        for code, shown in ((124, ["API-12"]), (127, ["API-12"]), (1, [])):
            done = subprocess.CompletedProcess(["ps"], code, "", "")
            with mock.patch.object(alive.commands, "outside", return_value=done):
                self.assertEqual(sorted(self.by_name()), shown, f"ps exit {code}")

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
