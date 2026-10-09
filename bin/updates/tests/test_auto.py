"""The automatic update (auto.py): one try per release on Update's safe path, one notification with what changed or
why not (none at night: the top's after_hours), a try again later for what may pass by itself, and the next try when
a job it waited for ends (retry: bin/jobwait.py retry). On the test kit with a test's top (fixtures.Top); the look
and the install given. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import auto, look, state  # noqa: E402
from updates.tests.fixtures import Top  # noqa: E402

UPDATED = {"ok": True, "updated": True, "to": "v1.1.0", "message": "updated v1.0.0 -> v1.1.0"}


class Case(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = dict(self.kit.config(), auto_update=True)
        for patch in (mock.patch.dict(os.environ), mock.patch.object(auto, "first_change", return_value="A thing."),
                      mock.patch.object(look, "local_state", side_effect=lambda *args: {"behind": 1,
                                                                                         "newVersion": "v1.1.0"})):
            patch.start()
            self.addCleanup(patch.stop)
        for name in ("DRY_RUN", "PR_WATCH_NOW"):
            os.environ.pop(name, None)

    def installs(self, answer):
        """apply()'s answer for the next tries."""
        patch = mock.patch.object(auto, "apply", return_value=answer)
        applied = patch.start()
        self.addCleanup(patch.stop)
        return applied


class Auto(Case):

    def test_an_update_says_what_changed_once_and_is_tried_once(self):
        applied = self.installs(UPDATED)
        top = Top()
        self.assertEqual(auto.auto(self.kit, top, self.config),
                         {"action": "updated", "message": "PR watch updated to v1.1.0: A thing."})
        self.assertEqual(applied.call_args, mock.call(self.kit, top, self.config, how="auto-updated", jobs="wait"),
                         "Update's safe path; a job in the way makes it wait")
        self.assertEqual(top.parts("notify"), [("PR watch updated to v1.1.0: A thing.", None)])
        saved = state.read_state(self.kit, self.config)
        self.assertEqual((saved["autoTried"], saved["notified"], saved["autoResult"]["ok"]), ("v1.1.0", "v1.1.0", True))
        self.assertEqual(auto.auto(self.kit, top, self.config), {"action": "none", "message": "already tried v1.1.0"})

    def test_at_night_it_sends_no_notification_and_off_it_tries_nothing(self):
        self.installs(UPDATED)
        top = Top(after_hours=True)
        self.assertEqual(auto.auto(self.kit, top, self.config)["action"], "updated")
        self.assertEqual(top.parts("notify"), [], "at night: the dialog says it")
        self.assertEqual(auto.auto(self.kit, top, dict(self.config, auto_update=False)),
                         {"action": "none", "message": "auto_update is off"})

    def test_a_refusal_is_said_once_with_what_to_do(self):
        self.installs({"ok": False, "message": "not updated: local changes to tracked files (bin/x.py)."})
        top = Top()
        self.assertEqual(auto.auto(self.kit, top, self.config)["action"], "refused")
        [(kind, args, fields)] = self.kit.reported
        self.assertEqual(args, ("updates", "warning", "Automatic update not installed: local changes to tracked files "
                                                      "(bin/x.py)."))
        self.assertEqual(top.parts("notify"), [("Update not installed: local changes to tracked files (bin/x.py).",
                                                "Use Update on the dashboard")])

    def test_one_that_may_pass_by_itself_waits_quietly_and_is_tried_again_later(self):
        self.installs({"ok": False, "retry": True, "message": "not updated: could not download PR-Watch-v1.1.0.dmg"})
        top = Top()
        answer = auto.auto(self.kit, top, self.config)
        self.assertEqual(answer["action"], "deferred")
        self.assertIn("trying again in 30 min", answer["message"])
        saved = state.read_state(self.kit, self.config)
        self.assertEqual((saved["autoWait"]["why"], saved["autoRetry"]["release"]),
                         ("could not download PR-Watch-v1.1.0.dmg", "v1.1.0"))
        self.assertEqual((top.parts("notify"), top.parts("job_ended")), ([], [()]))
        self.assertEqual(auto.auto(self.kit, top, self.config)["message"],
                         "v1.1.0 is tried again 30 min after the last try")

    def test_another_update_or_running_jobs_hold_it_with_nothing_said(self):
        self.installs({"ok": False, "retry": True, "busy": True, "message": "an update is already running"})
        top = Top()
        self.assertEqual(auto.auto(self.kit, top, self.config)["action"], "busy")
        self.installs({"ok": False, "waits": True, "message": "v1.1.0 found · not installed now: …"})
        self.assertEqual(auto.auto(self.kit, top, self.config)["action"], "deferred")
        self.assertEqual((top.asked, self.kit.reported), ([], []))


class Retry(Case):

    def test_one_that_met_another_update_waits_for_it_then_tries_again(self):
        answers = [{"action": "busy", "message": "an update is already running"},
                   {"action": "updated", "message": "PR watch updated to v1.1.0"}]
        with mock.patch.object(auto, "auto", side_effect=answers) as tried, \
                mock.patch.object(state, "installing_now", side_effect=[True, True, False]), \
                mock.patch.object(auto.time, "sleep") as sleep:
            self.assertEqual(auto.retry(self.kit, Top(), self.config)["action"], "updated")
        self.assertEqual((tried.call_count, sleep.call_count), (2, 2))
        with mock.patch.object(auto, "auto", return_value={"action": "deferred", "message": "m"}) as tried:
            self.assertEqual(auto.retry(self.kit, Top(), self.config)["action"], "deferred")
        self.assertEqual(tried.call_count, 1, "a wait is an answer: no second try")

    def test_one_with_nothing_to_do_drops_the_wait(self):
        """Update pressed meanwhile ("finish"): the copy is up to date, so the wait is spent; kept, every job's end and
        every timer turn would try again."""
        state.remember(self.kit, self.config, autoWait={"release": "v1.1.0", "jobs": ["the review of api #212"]})
        with mock.patch.object(auto, "auto", return_value={"action": "deferred", "message": "m"}):
            auto.retry(self.kit, Top(), self.config)
        self.assertEqual(state.read_state(self.kit, self.config)["autoWait"]["jobs"], ["the review of api #212"])
        with mock.patch.object(auto, "auto", return_value={"action": "none", "message": "up to date"}):
            auto.retry(self.kit, Top(), self.config)
        self.assertIsNone(state.read_state(self.kit, self.config)["autoWait"])


if __name__ == "__main__":
    unittest.main()
