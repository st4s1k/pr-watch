"""Update's safe path (apply.py): one update at a time, a look first, nothing but a fast-forward to the newest
release, the jobs it would change asked about first, the page told only while it swaps, and the top told once the
code was swapped (its dashboard restarts on it). On the test kit with a test's top (fixtures.Top); the look and the
install given, the update's lock a real one in the kit's folder. A real fast-forward and the desktop app's install:
tests/test_update.py, tests/test_app.py. Seconds."""
import os
import subprocess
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

    def test_a_download_an_update_left_goes_at_the_next(self):
        left = os.path.join(self.config["state_dir"], ".update-x1")
        os.makedirs(os.path.join(left, "disk"))
        with open(os.path.join(left, "PR-Watch-v1.0.9.dmg"), "w") as dmg:
            dmg.write("half")
        self.installed()
        self.apply()
        self.assertEqual([name for name in os.listdir(self.config["state_dir"]) if name.startswith(".update-")], [])

    def test_it_fast_forwards_clears_the_swaps_mark_after_and_tells_the_top(self):
        seen = []
        forward = self.installed()

        def swapped(*args):
            seen.append(state.read_state(self.kit, self.config).get("installing"))
            state.mark_installing(self.kit, self.config, "v1.1.0", app=False)   # the swap's own mark
            return SWAPPED
        forward.side_effect = swapped
        self.assertEqual(self.apply(), SWAPPED)
        self.assertEqual(seen, [None], "no cover before the install reaches its swap")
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
        self.assertNotIn("installing", state.read_state(self.kit, self.config), "held: the page is never covered")

    def test_a_mark_an_update_that_stopped_half_way_left_goes_before_the_look(self):
        state.mark_installing(self.kit, self.config, "v1.0.9", app=True)
        seen = []
        self.installed()
        with mock.patch.object(look, "fetch", side_effect=lambda config: seen.append(
                state.read_state(self.kit, self.config).get("installing")) or {}):
            self.apply()
        self.assertEqual(seen, [None], "no old cover while this update looks and downloads")

    def test_an_install_that_fails_leaves_no_mark(self):
        def broke(*args):
            state.mark_installing(self.kit, self.config, "v1.1.0", app=False)
            raise OSError("disk full")
        self.installed().side_effect = broke
        with self.assertRaises(OSError):
            self.apply()
        self.assertNotIn("installing", state.read_state(self.kit, self.config))


class FastForward(Case):
    """A checkout's install (apply.fast_forward): the page's mark goes up right before the merge, never while a check
    still runs. Git, the kept skill edits and the re-apply given."""

    def setUp(self):
        super().setUp()
        self.merged = []
        for patch in (mock.patch.object(apply.checkout, "changed_files", return_value=[]),
                      mock.patch.object(apply.checkout, "git", side_effect=self.git),
                      mock.patch.object(apply.editedskills, "keep_skill_edits", return_value=[]),
                      mock.patch.object(swap, "reapplied", return_value=(subprocess.CompletedProcess([], 0), [])),
                      mock.patch.object(swap, "settle", return_value=True)):
            patch.start()
            self.addCleanup(patch.stop)

    def git(self, *args):
        if args[0] == "merge":
            self.merged.append(state.read_state(self.kit, self.config).get("installing"))
        return ""

    def forward(self):
        return apply.fast_forward(self.kit, self.top, self.config, dict(INFO), "updated")

    def test_the_mark_goes_up_right_before_the_merge(self):
        self.assertTrue(self.forward()["updated"])
        self.assertEqual(len(self.merged), 1)
        self.assertEqual((self.merged[0]["version"], self.merged[0]["app"]), ("v1.1.0", False))

    def test_a_check_that_still_runs_writes_no_mark(self):
        with mock.patch.object(runlocks, "SWAP_WAIT", 0), runlocks.held(self.config["state_dir"], runlocks.CHECK):
            self.assertEqual(self.forward(), swap.CHECK_RUNS)
        self.assertEqual(self.merged, [])
        self.assertNotIn("installing", state.read_state(self.kit, self.config))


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
