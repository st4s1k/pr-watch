"""The desktop app's update through Update's safe path (apply.py, appinstall.py): the download and its checks run with
no cover on the page; the mark that covers it ("Updating to vX") goes up only right before the swap and goes once the
update ended, and a release held by a running review never writes it. A DMG hdiutil cannot attach is the release's
broken file when hdiutil says so, else the disk's fault. On the test kit with a test's top
(fixtures.Top); the download, the disk image, the signature check and the re-apply given, the app a folder in the
kit's. A real DMG and swap: tests/test_app.py. Seconds."""
import hashlib
import os
import shutil
import subprocess
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import appinstall, apply, hold, look, state, swap  # noqa: E402
from updates.tests.fixtures import JOB, Top  # noqa: E402

DMG = b"the disk image"
RELEASE = {"version": "v1.1.0", "url": "https://example.com/releases/v1.1.0",
           "dmg": {"name": "PR-Watch-v1.1.0.dmg"}, "sha": {"name": "PR-Watch-v1.1.0.dmg.sha256"}}
INFO = {"local": "v1.0.0", "remote": "v1.1.0", "version": "v1.0.0", "release": "v1.0.0", "newVersion": "v1.1.0",
        "behind": 1, "ahead": 0, "dirty": [], "ref": "releases", "releases": [RELEASE]}
REAL_RUN, REAL_RENAME = subprocess.run, os.rename


class Case(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()
        self.app = os.path.join(self.kit.folder, "Applications", "PR Watch.app")
        os.makedirs(os.path.join(self.app, "Contents"))
        self.marks = {"download": [], "swap": []}      # the page's mark when the download ran, when the swap ran
        self.attach_fails = None                         # what hdiutil says when it cannot attach the DMG
        for patch in (mock.patch.dict(os.environ), mock.patch.object(apply, "APP", self.app),
                      mock.patch.object(appinstall, "APP", self.app), mock.patch.object(hold, "APP", self.app),
                      mock.patch.object(look, "fetch", return_value={}),
                      mock.patch.object(look, "local_state", side_effect=lambda *args: dict(INFO)),
                      mock.patch.object(appinstall, "download", side_effect=self.download),
                      mock.patch.object(appinstall, "app_problem", return_value=None),
                      mock.patch.object(appinstall.subprocess, "run", side_effect=self.run_command),
                      mock.patch.object(appinstall.os, "rename", side_effect=self.rename),
                      mock.patch.object(swap, "reapplied", return_value=(subprocess.CompletedProcess([], 0), [])),
                      mock.patch.object(swap, "settle", return_value=True)):
            patch.start()
            self.addCleanup(patch.stop)
        os.environ.pop("DRY_RUN", None)

    def mark(self):
        return state.read_state(self.kit, self.config).get("installing")

    def download(self, asset, release, folder):
        self.marks["download"].append(self.mark())
        target = os.path.join(folder, asset["name"])
        with open(target, "wb") as out:
            out.write(hashlib.sha256(DMG).hexdigest().encode() if target.endswith(".sha256") else DMG)
        return target

    def run_command(self, command, *args, **options):
        """hdiutil attaches a disk that holds the app (or fails, saying attach_fails); ditto copies it; the rest runs
        as it would."""
        if command[:2] == ["hdiutil", "attach"]:
            if self.attach_fails:
                return subprocess.CompletedProcess(command, 1, "", self.attach_fails)
            os.makedirs(os.path.join(command[command.index("-mountpoint") + 1], "PR Watch.app", "Contents"))
        elif command[0] == "ditto":
            shutil.copytree(command[1], command[2])
        elif command[:2] != ["hdiutil", "detach"]:
            return REAL_RUN(command, *args, **options)
        return subprocess.CompletedProcess(command, 0, "", "")

    def rename(self, source, target):
        if source == self.app:
            self.marks["swap"].append(self.mark())
        return REAL_RENAME(source, target)

    def changes(self, *paths):
        """The downloaded app differs from this one in these files."""
        patch = mock.patch.object(appinstall.releasefiles, "changed", return_value=list(paths))
        patch.start()
        self.addCleanup(patch.stop)

    def remembered(self):
        """Every field update.json was given while the test ran."""
        patch = mock.patch.object(state, "remember", wraps=state.remember)
        given = patch.start()
        self.addCleanup(patch.stop)
        return given


class Cover(Case):

    def test_a_release_held_by_a_running_review_never_covers_the_page(self):
        self.changes("bin/background.py")
        self.top = Top(jobs=[JOB])
        given = self.remembered()
        answer = apply.apply(self.kit, self.top, dict(self.config, auto_update=True), how="auto-updated", jobs="wait")
        self.assertTrue(answer["waits"], answer)
        self.assertEqual(self.marks, {"download": [None, None], "swap": []}, "downloaded quietly, nothing swapped")
        self.assertFalse([call for call in given.call_args_list if "installing" in call.kwargs],
                         "no cover for a release that waits")
        self.assertIsNone(self.mark())
        self.assertTrue(os.path.isdir(self.app), "this app stays")

    def test_one_that_installs_covers_the_page_right_before_the_swap_and_uncovers_it_after(self):
        self.changes("dashboard/index.html")
        answer = apply.apply(self.kit, Top(), self.config, how="auto-updated", jobs="wait")
        self.assertTrue(answer["updated"], answer)
        self.assertEqual(self.marks["download"], [None, None], "no cover while it downloads and checks")
        self.assertEqual(len(self.marks["swap"]), 1)
        self.assertEqual((self.marks["swap"][0]["version"], self.marks["swap"][0]["app"]), ("v1.1.0", True))
        self.assertIsNone(self.mark(), "done: the cover goes")


class Attach(Case):
    """hdiutil cannot attach the DMG whose SHA-256 matched (v1.152.2's: "corrupt image", with 246 GB free)."""

    def failed(self, said):
        """The update with hdiutil saying `said`: (the Errors record's message, its fields)."""
        self.attach_fails = said
        answer = appinstall.install_app(self.kit, Top(), self.config, dict(INFO), "updated")
        [(kind, (source, severity, message), fields)] = self.kit.reported
        self.assertEqual((answer["ok"], kind, source, severity), (False, "report", "updates", "error"))
        self.assertTrue(os.path.isdir(self.app), "this app stays")
        return message, fields

    def test_a_dmg_that_will_not_open_is_the_releases_broken_file_not_the_disk(self):
        for said in ("hdiutil: attach failed - corrupt image", "hdiutil: attach failed - image not recognized"):
            with self.subTest(said=said):
                self.kit.reported.clear()
                message, fields = self.failed(said + "\n")
                self.assertEqual(message, f"Update to v1.1.0 not installed: the DMG of v1.1.0 will not open ({said}); "
                                          "nothing was changed")
                self.assertEqual((fields["fix_hint"], fields["detail"]),
                                 (appinstall.APP_HINTS["check"], "check: " + said))

    def test_another_attach_failure_still_points_at_the_disk(self):
        message, fields = self.failed("hdiutil: attach failed - Resource busy\n")
        self.assertEqual(message, "Update to v1.1.0 not installed: hdiutil: attach failed - Resource busy")
        self.assertIn("Check the free disk space", fields["fix_hint"])
        self.assertTrue(fields["detail"].startswith("copy: hdiutil: attach failed - Resource busy"), fields["detail"])


if __name__ == "__main__":
    unittest.main()
