"""Whether a release found may install now (hold.py): what Update does when the release changes what running jobs
use (ask, wait, finish, stop), the automatic update's wait (update.json's autoWait), and Check for updates with
auto-update on. On the test kit, with a test's top (fixtures.Top): the jobs that run, Stop and the kept version are
the top's. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import hold, look, state  # noqa: E402
from updates.tests.fixtures import BY_HAND, JOB, Top  # noqa: E402

INFO = {"newVersion": "v1.1.0", "version": "v1.0.0", "local": "a" * 40, "remote": "b" * 40}


class Case(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()

    def changes(self, groups):
        """The release changes these groups (a checkout's git diff, as release_groups reads it)."""
        patch = mock.patch.object(hold, "release_groups", return_value=groups)
        patch.start()
        self.addCleanup(patch.stop)


class Hold(Case):

    def test_stop_stops_the_passes_first_and_keeps_only_for_what_goes_on_through_a_link(self):
        self.changes(["jobs"])
        top = Top(jobs=[JOB, BY_HAND])
        self.assertIsNone(hold.hold(self.kit, top, self.config, INFO, "stop"))
        self.assertEqual((top.parts("stop_jobs"), top.parts("keep_for_jobs")), ([([JOB, BY_HAND],)], []),
                         "the review run by hand goes on: not kept, it calls the installed files")
        top = Top(jobs=[JOB, BY_HAND])
        self.assertIsNone(hold.hold(self.kit, top, self.config, INFO, "finish"))
        self.assertEqual((top.parts("stop_jobs"), top.parts("keep_for_jobs")), ([], [("v1.0.0",)]),
                         "finish: the jobs end on the version kept for them")

    def test_ask_and_wait_change_nothing(self):
        self.changes(["jobs"])
        top = Top(jobs=[JOB, BY_HAND])
        answer = hold.hold(self.kit, top, self.config, INFO, "ask")
        self.assertEqual((answer["ask"]["running"], answer["ask"]["changes"]),
                         (["api #212 · step 4/6 Find", "by hand · review run by hand · goes on with the new files"],
                          ["review machinery (bin/, skills/)"]))
        self.assertEqual((top.parts("stop_jobs"), top.parts("keep_for_jobs")), ([], []))
        with mock.patch.object(hold, "held_line", return_value="line"):
            self.assertEqual(hold.hold(self.kit, top, self.config, INFO, "wait"), {"ok": False, "waits": True,
                                                                                   "message": "line"})
        self.assertIsNone(hold.hold(self.kit, Top(), self.config, INFO, "ask"), "nothing in the way: it installs")

    def test_a_release_of_app_files_only_installs_while_jobs_run(self):
        self.changes(["app"])
        top = Top(jobs=[JOB])
        self.assertIsNone(hold.hold(self.kit, top, self.config, INFO, "wait"))
        self.assertEqual(top.parts("running_jobs"), [], "no job file changes: the jobs are not even asked for")

    def test_the_app_knows_what_a_release_changes_once_its_download_was_compared(self):
        """The app compares a release's files after its download (update.json's "touches"): a later try, and Check for
        updates, know it without a download; another release is not known yet."""
        state.remember(self.kit, self.config, touches={"release": "v1.1.0", "groups": ["jobs", "app"]})
        with mock.patch.object(hold, "APP", "/Applications/PR Watch.app"):
            self.assertEqual(hold.release_groups(self.kit, self.config, INFO), ["jobs", "app"])
            self.assertIsNone(hold.release_groups(self.kit, self.config, dict(INFO, newVersion="v1.2.0")))


class Wait(Case):

    def test_a_wait_is_written_said_once_per_release_and_reason_and_tries_a_job_that_ended(self):
        """A job that ended between the try's look at the jobs and its write of the wait: the top's job_ended()
        tries again (bin/jobwait.py)."""
        top = Top(next_look=120)
        hold.wait_auto(self.kit, top, self.config, "v1.1.0", "why", jobs=["the review of api #212"])
        wait = state.read_state(self.kit, self.config)["autoWait"]
        self.assertEqual((wait["release"], wait["why"], wait["jobs"]), ("v1.1.0", "why", ["the review of api #212"]))
        self.assertEqual(top.parts("job_ended"), [()], "the wait is written first, then a job's end tries it")
        self.assertEqual(top.parts("next_look"), [()], "its next try: the watcher's next look")
        hold.wait_auto(self.kit, top, self.config, "v1.1.0", "why", after=1800)
        hold.wait_auto(self.kit, top, self.config, "v1.1.0", "another why", after=1800)
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            lines = source.read().splitlines()
        self.assertEqual([line.split(" pr-watch ", 1)[1] for line in lines],
                         ["auto-update of v1.1.0 not now: why", "auto-update of v1.1.0 not now: another why"])
        self.assertEqual(len(top.parts("next_look")), 1, "after: no look asked")

    def test_a_release_that_waits_for_jobs_says_why_and_with_auto_update_writes_its_wait(self):
        top = Top()
        line = hold.held_line(self.kit, top, dict(self.config, auto_update=True), "v1.1.0", [JOB])
        self.assertEqual(line, "v1.1.0 found · not installed now: it changes the review machinery while the review "
                               "of api #212 runs · it installs when that ends, or press Update")
        self.assertEqual(state.read_state(self.kit, self.config)["autoWait"]["jobs"], ["the review of api #212"])
        state.remember(self.kit, self.config, autoWait=None)
        hold.held_line(self.kit, top, self.config, "v1.1.0", [JOB])
        self.assertIsNone(state.read_state(self.kit, self.config)["autoWait"], "auto-update off: nothing waits")


class LookNow(Case):

    def looked(self, **info):
        found = dict({"newVersion": "v1.1.0", "behind": 1, "version": "v1.0.0"}, **info)
        patch = mock.patch.object(look, "check", return_value=found)
        patch.start()
        self.addCleanup(patch.stop)

    def test_with_auto_update_on_a_safe_release_installs_at_once_and_one_in_the_way_waits(self):
        self.looked()
        config = dict(self.config, auto_update=True)
        self.changes(["app"])
        self.assertEqual(hold.look_now(self.kit, Top(jobs=[JOB]), config, None),
                         {"ok": True, "message": "v1.1.0 is available; installing it now", "install": True,
                          "notNow": None})
        self.changes(["jobs"])
        answer = hold.look_now(self.kit, Top(jobs=[JOB]), config, None)
        self.assertEqual((answer["install"], answer["notNow"]),
                         (False, "it changes the review machinery while the review of api #212 runs"))
        self.assertIn("it installs when that ends, or press Update", answer["message"])

    def test_a_config_that_does_not_parse_or_local_changes_keep_it_from_installing(self):
        self.looked(dirty=["bin/x.py"])
        config = dict(self.config, auto_update=True)
        top = Top(jobs=[JOB])
        answer = hold.look_now(self.kit, top, config, "config.json does not parse")
        self.assertEqual((answer["install"], answer["notNow"]),
                         (False, "config.json does not parse: Undo last save first"))
        self.assertEqual(top.parts("running_jobs"), [], "broken: the jobs are not asked for")
        self.changes(["app"])
        self.assertEqual(hold.look_now(self.kit, top, config, None)["notNow"], "this copy has local changes")


if __name__ == "__main__":
    unittest.main()
