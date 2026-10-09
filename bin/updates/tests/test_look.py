"""The look for a new release (look.py): update.json as a look leaves it, its records in the Errors panel (a failed
look, the network's one record through the top, a look with no release), and the status a page reads with the jobs a
wait names now. On the test kit with a test's top (fixtures.Top); the fetch and the local part given. A checkout's
look against a real remote: tests/test_update.py. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import look, state  # noqa: E402
from updates.tests.fixtures import JOB, Top  # noqa: E402

FOUND = {"behind": 1, "newVersion": "v1.1.0", "version": "v1.0.0", "ref": "origin/main"}


class Case(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()

    def patch(self, name, **how):
        patch = mock.patch.object(look, name, **how)
        patch.start()
        self.addCleanup(patch.stop)

    def records(self, kind="report"):
        return [(args, fields) for found, args, fields in self.kit.reported if found == kind]


class Check(Case):

    def test_a_look_keeps_the_automatic_update_s_record_and_one_seen_needs_no_notification(self):
        state.remember(self.kit, self.config, autoTried="v1.0.0", notified="v1.0.0", installing={"version": "v1.1.0"})
        self.patch("fetch", return_value=None)
        self.patch("local_state", side_effect=lambda *args: dict(FOUND))
        self.patch("update_host", return_value="github.com")
        top = Top()
        info = look.check(self.kit, top, self.config, seen=True)
        self.assertEqual((info["autoTried"], info["notified"], info["installing"]),
                         ("v1.0.0", "v1.1.0", {"version": "v1.1.0"}), "Check for updates showed it: no notification")
        self.assertEqual(state.read_state(self.kit, self.config)["newVersion"], "v1.1.0")
        self.assertEqual(top.parts("network_recovered"), [("github.com",)])
        self.assertEqual(look.check(self.kit, top, self.config, write=False)["notified"], "v1.1.0", "kept")

    def test_a_look_that_fails_keeps_the_last_one_and_says_why_once_it_cannot_reach_the_host(self):
        state.remember(self.kit, self.config, newVersion="v1.1.0", behind=1)
        self.patch("fetch", side_effect=RuntimeError("fetch failed: can't reach github.com"))
        self.patch("update_host", return_value="github.com")
        top = Top()
        info = look.check(self.kit, top, self.config)
        self.assertEqual((info["newVersion"], info["error"]), ("v1.1.0", "fetch failed: can't reach github.com"))
        self.assertEqual(top.parts("network_failure"), [("github.com", "update check")])
        self.assertEqual(self.records(), [], "the network's one record says it")
        self.patch("fetch", side_effect=RuntimeError("fetch failed: no access"))
        look.check(self.kit, top, self.config)
        [(args, fields)] = self.records()
        self.assertEqual(args, ("updates", "warning", "Update check failed: fetch failed: no access"))
        self.assertIn("tried again in 30 min", fields["fix_hint"])


class Report(Case):

    def test_a_look_that_works_again_recovers_and_one_that_finds_no_release_says_so(self):
        self.patch("update_host", return_value=None)
        look.report_look(self.kit, Top(), self.config, {"newVersion": None, "ref": "origin/main"}, {"error": "x"})
        self.assertEqual(self.records("recovered"), [(("updates", "Update check failed: x"),
                                                      {"state_dir": self.config["state_dir"]})])
        [(args, fields)] = self.records()
        self.assertEqual((args, fields["recovers"]), (("updates", "info", look.NO_RELEASE), True))
        self.assertIn("origin/main has no release tag", fields["detail"])
        look.report_look(self.kit, Top(), self.config, {"newVersion": None, "betasOnly": True}, {})
        self.assertEqual(len(self.records()), 1, "betas only: a release there, not the missing one")
        look.report_look(self.kit, Top(), self.config, {"newVersion": "v1.1.0"}, {"newVersion": None})
        self.assertEqual(self.records("recovered")[-1][0], ("updates", look.NO_RELEASE))


class Status(Case):
    WAIT = {"release": "v1.1.0", "jobs": ["the review of api #212", "the review of web #9"], "why": "x", "at": "x",
            "next": "y"}

    def test_it_says_the_jobs_that_run_now_and_none_while_shut_down_or_for_another_release(self):
        state.remember(self.kit, self.config, autoWait=self.WAIT, checkedAt="2030-01-01T10:00:00Z")
        self.patch("local_state", side_effect=lambda *args: {"behind": 1, "newVersion": "v1.1.0"})
        config = dict(self.config, auto_update=True)
        top = Top(jobs=[JOB])
        info = look.status(self.kit, top, config)
        self.assertEqual((info["autoWait"]["jobs"], info["checkedAt"], info["autoUpdate"]),
                         (["the review of api #212"], "2030-01-01T10:00:00Z", True), "web #9 ended since")
        top.shut = {"since": "x", "by": "shut down"}
        self.assertIsNone(look.status(self.kit, top, config)["autoWait"], "shut down: nothing tries")
        top.shut = None
        state.remember(self.kit, self.config, autoWait=dict(self.WAIT, release="v1.0.5"))
        self.assertIsNone(look.status(self.kit, top, config)["autoWait"], "a wait for an older release is spent")

    def test_a_local_part_that_fails_says_why_and_an_update_that_stopped_half_way_installs_nothing(self):
        state.remember(self.kit, self.config, installing={"version": "v1.1.0"}, error="fetch failed")
        self.patch("local_state", side_effect=RuntimeError("not a git checkout"))
        info = look.status(self.kit, Top(), self.config)
        self.assertEqual((info["error"], info["installing"]), ("not a git checkout", None),
                         "no update holds its lock: the mark it left is not true")


if __name__ == "__main__":
    unittest.main()
