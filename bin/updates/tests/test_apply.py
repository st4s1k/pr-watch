"""Update's safe path (apply.py): one update at a time, a look first, nothing but a fast-forward to the newest
release, the jobs it would change asked about first, the page told while it installs, and the top told once the code
was swapped (its dashboard restarts on it). On the test kit with a test's top (fixtures.Top); the look and the
install given, the update's lock a real one in the kit's folder. A real fast-forward and the desktop app's install:
tests/test_update.py, tests/test_app.py. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import runlocks  # noqa: E402
from kit import Kit  # noqa: E402
from updates import apply, hold, look, state, swap  # noqa: E402
from updates.tests.fixtures import Top  # noqa: E402

INFO = {"local": "a" * 40, "remote": "b" * 40, "version": "v1.0.0", "release": "v1.0.0", "newVersion": "v1.1.0",
        "behind": 2, "ahead": 0, "dirty": [], "ref": "origin/main", "betas": ["v1.2.0"], "fullReleases": ["v1.1.0"]}
SWAPPED = {"ok": True, "updated": True, "message": "updated v1.0.0 -> v1.1.0", "from": "v1.0.0", "to": "v1.1.0"}


class Case(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()
        self.top = Top()
        for patch in (mock.patch.dict(os.environ), mock.patch.object(apply, "APP", None),
                      mock.patch.object(look, "fetch", return_value={"betas": ["v1.2.0"], "fullReleases": ["v1.1.0"]}),
                      mock.patch.object(hold, "release_groups", return_value=["app"])):   # no job file: no job asked
            patch.start()
            self.addCleanup(patch.stop)
        os.environ.pop("DRY_RUN", None)
        self.looked()

    def looked(self, **info):
        """The look apply() makes finds this."""
        patch = mock.patch.object(look, "local_state", side_effect=lambda *args: dict(INFO, **info))
        patch.start()
        self.addCleanup(patch.stop)

    def installed(self, answer=SWAPPED):
        """The fast-forward, as it went."""
        patch = mock.patch.object(apply, "fast_forward", return_value=answer)
        done = patch.start()
        self.addCleanup(patch.stop)
        return done

    def apply(self, **options):
        return apply.apply(self.kit, self.top, self.config, **options)


class Apply(Case):

    def test_it_fast_forwards_tells_the_page_while_it_installs_and_tells_the_top_after(self):
        seen = []
        forward = self.installed()
        forward.side_effect = lambda *args: seen.append(state.read_state(self.kit, self.config).get("installing")) \
            or SWAPPED
        self.assertEqual(self.apply(), SWAPPED)
        self.assertEqual(seen[0]["version"], "v1.1.0", "the page says which release installs")
        saved = state.read_state(self.kit, self.config)
        self.assertNotIn("installing", saved, "done: no mark left")
        self.assertEqual((saved["betas"], saved["fullReleases"]), (["v1.2.0"], ["v1.1.0"]), "a checkout's marks kept")
        self.assertEqual(self.top.parts("after_update"), [(True,)], "swapped: the top restarts its dashboard")

    def test_one_update_at_a_time(self):
        forward = self.installed()
        with runlocks.held(self.config["state_dir"], runlocks.UPDATE):
            self.assertEqual(self.apply(), {"ok": False, "retry": True, "busy": True,
                                            "message": "an update is already running"})
        self.assertEqual((forward.call_count, self.top.asked), (0, []))

    def test_only_a_fast_forward_to_a_newer_release(self):
        forward = self.installed()
        cases = [({"dirty": ["bin/x.py"]}, "not updated: local changes to tracked files (bin/x.py)"),
                 ({"ahead": 1}, "not updated: this copy and v1.1.0 have diverged"),
                 ({"behind": 0, "version": "v1.1.0"}, "already up to date at v1.1.0"),
                 ({"newVersion": None}, "no release on origin/main yet"),
                 ({"newVersion": None, "betasOnly": True}, "already up to date at v1.0.0: newer versions are betas"),
                 ({"error": "the current branch has no upstream"}, "the current branch has no upstream")]
        for info, said in cases:
            with self.subTest(said=said):
                self.looked(**info)
                self.assertTrue(self.apply()["message"].startswith(said))
        self.assertEqual(forward.call_count, 0)

    def test_a_look_that_cannot_fetch_may_pass_by_itself(self):
        with mock.patch.object(look, "fetch", side_effect=RuntimeError("fetch failed: offline")):
            self.assertEqual(self.apply(), {"ok": False, "retry": True,
                                            "message": "could not fetch the update: fetch failed: offline"})

    def test_a_dry_run_says_what_it_would_do_and_changes_nothing(self):
        forward = self.installed()
        os.environ["DRY_RUN"] = "1"
        self.assertEqual(self.apply()["message"], "dry run: would fast-forward v1.0.0 -> v1.1.0 (2 commit(s))")
        self.assertEqual((forward.call_count, state.read_state(self.kit, self.config)), (0, {}))

    def test_jobs_it_would_change_hold_it(self):
        forward = self.installed()
        with mock.patch.object(hold, "hold", return_value={"ok": False, "waits": True, "message": "line"}) as held:
            self.assertEqual(self.apply(jobs="wait"), {"ok": False, "waits": True, "message": "line"})
        self.assertEqual(held.call_args[0][4], "wait")
        self.assertEqual((forward.call_count, self.top.parts("after_update")), (0, []))


class Finished(unittest.TestCase):
    """What an installed update says: done, or what it did not finish (bin/reapply.py's steps)."""

    def test_done_a_watcher_not_loaded_again_or_a_re_apply_that_failed(self):
        self.assertEqual(swap.finished("v1.0.0 -> v1.1.0", [], True), "updated v1.0.0 -> v1.1.0")
        steps = ["skills unchanged", swap.RELOAD_FAILED + "launchctl bootstrap failed: 5"]
        self.assertEqual(swap.unfinished(steps), "launchctl bootstrap failed: 5")
        self.assertIn("the watcher could not be loaded again (launchctl bootstrap failed: 5). Press Power on",
                      swap.finished("v1.0.0 -> v1.1.0", steps, False))
        self.assertIn("re-applying it failed", swap.finished("v1.0.0 -> v1.1.0", ["skills unchanged"], False))
        self.assertIsNone(swap.unfinished(["watcher reloaded"]))


if __name__ == "__main__":
    unittest.main()
