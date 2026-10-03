"""What a running job uses (bin/jobfiles.py): the release's files in two groups, the jobs that run, and the sessions'
links that keep a version through an update. No sandbox: temporary folders, the ps listing and the sessions' state
given."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from types import SimpleNamespace
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import jobfiles  # noqa: E402
import update  # noqa: E402


class Groups(unittest.TestCase):

    def test_every_tracked_file_is_in_exactly_one_group(self):
        tracked = subprocess.run(["git", "-C", REPO, "ls-files"], capture_output=True, text=True, check=True).stdout
        for path in tracked.splitlines():
            with self.subTest(path=path):
                self.assertIn(jobfiles.group(path), ("jobs", "app"), "add it to JOB_PATHS or APP_PATHS")
        for path in ("VERSION", "UPSTREAM", "skills.sha256"):           # written into the app by bin/build-app.sh
            self.assertEqual(jobfiles.group(path), "app")

    def test_what_a_running_job_uses_is_a_job_file(self):
        self.assertEqual([jobfiles.group(path) for path in ("bin/watch-prs.py", "skills/pr-review/SKILL.md",
                                                             "launchd/pr-watch.plist.template", "dashboard/index.html")],
                         ["jobs", "jobs", "jobs", "app"])
        self.assertEqual(jobfiles.groups(["dashboard/index.html", "CHANGELOG.md"]), ["app"])
        self.assertEqual(jobfiles.groups(["CHANGELOG.md", "bin/prwatch.py"]), ["jobs", "app"])
        self.assertEqual(jobfiles.groups(["somewhere/new.py"]), ["jobs"], "a path no list names: a job's, to be safe")

    def test_two_copies_compared_by_their_files(self):
        with tempfile.TemporaryDirectory() as folder:
            old, new = os.path.join(folder, "old"), os.path.join(folder, "new")
            for root in (old, new):
                for path in ("bin/a.py", "dashboard/x.html", "bin/__pycache__/a.pyc"):
                    os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
                    with open(os.path.join(root, path), "w") as out:
                        out.write(root if path.endswith(".pyc") else path)
            with open(os.path.join(new, "dashboard", "x.html"), "w") as out:
                out.write("changed")
            self.assertEqual(jobfiles.changed(old, new), ["dashboard/x.html"], "the bytecode cache is never compared")
            os.remove(os.path.join(new, "bin", "a.py"))
            self.assertEqual(jobfiles.groups(jobfiles.changed(old, new)), ["jobs", "app"], "a file gone is a change")


class Running(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state}
        os.makedirs(os.path.join(self.state, "background"))

    def sessions(self, records):
        with open(os.path.join(self.state, "background", "sessions.json"), "w") as out:
            json.dump(records, out)

    def running(self, ps="", channels=None, alive=True):
        step = {"step": 4, "of": 6, "name": "Find"}
        with mock.patch.object(jobfiles.prwatch, "outside", return_value=SimpleNamespace(stdout=ps)), \
                mock.patch.object(background, "progress", side_effect=lambda config, name: step if name.endswith("212") else None), \
                mock.patch.object(background, "alive", return_value=alive), \
                mock.patch("channel.records", return_value=channels or {}), \
                mock.patch.dict(os.environ, {"PR_WATCH_REVIEW_PATTERN": ""}):
            return jobfiles.running(self.config)

    def test_the_passes_that_run_the_channels_and_a_review_by_hand(self):
        self.sessions({"pr-watch-api-212": {"name": "pr-watch-api-212", "repo": "api", "pr": 212, "session": "s1"},
                       "pr-watch-web-77": {"name": "pr-watch-web-77", "repo": "web", "pr": 77, "private": True},
                       "pr-watch-web-78": {"name": "pr-watch-web-78", "repo": "web", "pr": 78, "conflict": {"files": ["a.py"]}},
                       "pr-watch-api-9": {"name": "pr-watch-api-9", "repo": "api", "pr": 9, "passEndedAt": "x"}})
        os.makedirs(jobfiles.home(self.config, "s1"))     # started with its link
        jobs = self.running(channels={"api#9": {"tmux": "pr-watch-api-9"}, "web#77": {"tmux": "pr-watch-web-77"},
                                      "web#5": {"tmux": "t", "closing": True}})
        self.assertEqual([jobfiles.row(job) for job in jobs],
                         ["api #212 · step 4/6 Find", "web #77 · private review · goes on with the new files",
                          "web #78 · conflict pass · goes on with the new files", "api #9 · channel · goes on with the new files"],
                         "a pass done only counts while its channel is open; only s1 started with its link")
        self.assertEqual(jobfiles.why(jobs[:1]), "it changes the review machinery while the review of api #212 runs")
        self.assertEqual(jobfiles.why(jobs[1:3]), "it changes the review machinery while the private review of web #77 "
                                                  "and the conflict pass of web #78 run")
        app = "/Applications/PR Watch.app/Contents/Resources/pr-watch"
        linked = f"/usr/bin/python3 {jobfiles.home(self.config, 's1')}/PR Watch.app/Contents/Resources/pr-watch/bin/review-status.py api 212"
        by_hand = f"/usr/bin/python3 {app}/bin/review-status.py acme/api 3 9002 /tmp/s2"
        self.assertNotIn("review run by hand", [job["kind"] for job in self.running(ps=linked)])
        self.assertEqual(self.running(ps=linked + "\n" + by_hand)[-1],
                         {"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False})
        self.assertEqual(jobfiles.row(self.running(ps=by_hand)[-1]), "by hand · review run by hand · goes on with the new files")
        self.assertEqual(jobfiles.why(self.running(ps=by_hand)[-1:]),
                         "it changes the review machinery while a review run by hand runs")

    def test_a_recheck_in_a_session_whose_pass_is_over_counts(self):
        """Typed into a review's window after its pass ("recheck"), or into a reopened session: its status loop runs
        through the session's link, while sessions.json says the pass is over."""
        self.sessions({"pr-watch-api-9": {"name": "pr-watch-api-9", "repo": "api", "pr": 9, "session": "s9", "passEndedAt": "x"}})
        with open(os.path.join(self.state, "background", "reopened.json"), "w") as out:
            json.dump({"pr-watch-web-4-reopened": {"repo": "web", "pr": 4, "session": "s4"}}, out)
        loops = "\n".join(f"/usr/bin/python3 {jobfiles.home(self.config, session)}/pr-watch/bin/review-status.py x"
                          for session in ("s9", "s4", "s4"))
        self.assertEqual([jobfiles.row(job) for job in self.running(ps=loops)], ["api #9 · recheck", "web #4 · recheck"])

    def test_a_pass_from_before_links_is_not_counted_twice(self):
        """A pass a version before links started calls the scripts in the app: its status loop is its, not a review
        run by hand."""
        self.sessions({"pr-watch-api-212": {"name": "pr-watch-api-212", "repo": "api", "pr": 212, "session": "old"}})
        loop = "/usr/bin/python3 /Applications/PR Watch.app/Contents/Resources/pr-watch/bin/review-status.py api 212"
        self.assertEqual([job["kind"] for job in self.running(ps=loop)], ["review"])
        self.assertEqual(self.running(alive=False, channels={"api#1": {"tmux": "gone"}}),
                         [{"pr": "api #212", "kind": "review", "step": "step 4/6 Find", "stop": ["api", 212], "kept": False}])


class Links(unittest.TestCase):
    """A session's link to the installed copy, the copy kept for it through an update, and both gone after it."""

    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root, True)
        self.state = os.path.join(self.root, "state")
        self.config = {"state_dir": self.state}
        self.app = os.path.join(self.root, "Applications", "PR Watch.app")
        os.makedirs(os.path.join(self.app, "Contents", "Resources", "pr-watch", "bin"))
        self.write("v1")
        patch = mock.patch.multiple(jobfiles.prwatch, APP=self.app,
                                    REPO_DIR=os.path.join(self.app, "Contents", "Resources", "pr-watch"))
        patch.start()
        self.addCleanup(patch.stop)

    def write(self, text):
        with open(os.path.join(self.app, "Contents", "Resources", "pr-watch", "bin", "watch-prs.py"), "w") as out:
            out.write(text)

    def read(self, here):
        with open(os.path.join(here, "watch-prs.py")) as source:
            return source.read()

    def test_a_running_session_keeps_its_version_and_a_new_one_gets_the_new_one(self):
        here = jobfiles.link(self.config, "s1")
        self.assertEqual(here, os.path.join(self.state, "jobs", "s1", "PR Watch.app", "Contents", "Resources", "pr-watch", "bin"))
        self.assertEqual(jobfiles.prwatch.app_of(os.path.dirname(here)), os.path.dirname(os.path.dirname(os.path.dirname(
            os.path.dirname(here)))), "through its link it is still an app: its state folder is the app's")
        self.assertEqual(jobfiles.scripts(here)[0], os.path.join(here, "watch-prs.py"))
        kept = jobfiles.keep(self.config, "v1.0.0")
        self.write("v2")                                   # the update swaps the app
        self.assertEqual((kept, self.read(here)), (os.path.join(self.state, "app-old", "v1.0.0", "PR Watch.app"), "v1"))
        self.assertEqual(jobfiles.keep(self.config, "v1.0.0"), kept, "kept once")
        self.assertEqual(self.read(jobfiles.link(self.config, "s2")), "v2", "a session that starts now: the new one")
        now = datetime.now(timezone.utc)
        jobfiles.prune(self.config, [{"session": "s1"}, "not a record"], now + timedelta(hours=1))
        self.assertEqual(sorted(os.listdir(os.path.join(self.state, "jobs"))), ["s1"], "s2: gone; s1 runs")
        self.assertTrue(os.path.isdir(kept))
        jobfiles.prune(self.config, [], now)
        self.assertTrue(os.path.isdir(kept), "a link this young may be a session that starts: kept")
        shutil.rmtree(os.path.join(self.state, "jobs", "s1"))
        jobfiles.prune(self.config, [], now)
        self.assertTrue(os.path.isdir(kept), "no link to it, but this young: keep() may be making it")
        jobfiles.prune(self.config, [], now + timedelta(hours=1))
        self.assertEqual((os.listdir(os.path.join(self.state, "jobs")), os.listdir(os.path.join(self.state, "app-old"))),
                         ([], []))

    def test_a_session_reopened_after_an_update_calls_the_new_version(self):
        here = jobfiles.link(self.config, "s1")
        jobfiles.keep(self.config, "v1.0.0")
        self.write("v2")
        self.assertEqual(self.read(here), "v1")
        self.assertEqual(self.read(jobfiles.link(self.config, "s1")), "v2", "--resume: the same session id, the version now")


class Hold(unittest.TestCase):
    """update.hold(): what Update does when the release changes what running jobs use."""
    INFO = {"newVersion": "v1.1.0", "version": "v1.0.0"}
    JOBS = [{"pr": "api #212", "kind": "review", "step": None, "stop": ["api", 212], "kept": True},
            {"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False}]

    def hold(self, jobs, running=JOBS):
        config = {"state_dir": "/nowhere"}
        with mock.patch.object(update, "in_the_way", return_value=running), \
                mock.patch.object(update, "release_groups", return_value=["jobs"]), \
                mock.patch.object(background, "end") as end, mock.patch.object(jobfiles, "keep") as keep:
            answer = update.hold(config, self.INFO, jobs)
        return answer, end.call_args_list, keep.call_args_list

    def test_stop_stops_the_passes_first_and_keeps_only_for_what_goes_on_through_a_link(self):
        answer, ended, kept = self.hold("stop")
        self.assertEqual((answer, ended, kept), (None, [mock.call({"state_dir": "/nowhere"}, "api", 212, by="Update")], []),
                         "the review run by hand goes on: not kept, it calls the installed files")
        answer, ended, kept = self.hold("finish")
        self.assertEqual((answer, ended, len(kept)), (None, [], 1))

    def test_ask_and_wait_change_nothing(self):
        answer, ended, kept = self.hold("ask")
        self.assertEqual((answer["ask"]["running"], answer["ask"]["changes"], ended, kept),
                         (["api #212 · review", "by hand · review run by hand · goes on with the new files"],
                          ["review machinery (bin/, skills/)"], [], []))
        with mock.patch.object(update, "held_line", return_value="line"):
            self.assertEqual(self.hold("wait")[0], {"ok": False, "waits": True, "message": "line"})
        self.assertIsNone(self.hold("ask", running=[])[0], "nothing in the way: it installs")


    def test_the_app_knows_what_a_release_changes_once_its_download_was_compared(self):
        """The app compares a release's files after its download (update.json's "touches"): a later try, and Check for
        updates, know it without a download; another release is not known yet."""
        saved = {"touches": {"release": "v1.1.0", "groups": ["jobs", "app"]}}
        with mock.patch.object(update, "APP", "/Applications/PR Watch.app"), \
                mock.patch.object(update, "read_state", return_value=saved):
            self.assertEqual(update.release_groups({}, self.INFO), ["jobs", "app"])
            self.assertIsNone(update.release_groups({}, dict(self.INFO, newVersion="v1.2.0")))


if __name__ == "__main__":
    unittest.main()
