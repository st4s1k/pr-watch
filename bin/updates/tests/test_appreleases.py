"""The desktop app's look (appreleases.py) on GitHub's release list, at v1.1.0 unless a test says else, on LISTED: a
draft v1.3.0, a beta v1.2.0, then v1.1.0 and v1.0.0 (Beta updates: test_releases.py). On the test kit, the app's
files patched; a remote's place as bin/release.sh writes it. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from updates import appreleases, releases, state  # noqa: E402
from updates.tests.fixtures import LISTED, release  # noqa: E402


class AppLook(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()
        self.running("v1.1.0")
        for patch in (mock.patch.object(appreleases, "app_upstream", return_value=("github.com", "acme/pr-watch")),
                      mock.patch.object(appreleases, "read_file", return_value=""),          # the app's CHANGELOG.md
                      mock.patch.object(releases, "listed", return_value=LISTED)):
            patch.start()
            self.addCleanup(patch.stop)

    def running(self, version):
        patch = mock.patch.object(appreleases, "app_version", return_value=version)
        patch.start()
        self.addCleanup(patch.stop)

    def look(self, **config):
        return appreleases.app_state(self.kit, dict(self.config, **config), appreleases.app_releases())

    def test_the_beta_is_listed_and_marked_the_draft_is_not(self):
        listed = appreleases.app_releases()
        self.assertEqual([(entry["version"], entry["beta"]) for entry in listed],
                         [("v1.2.0", True), ("v1.1.0", False), ("v1.0.0", False)])
        self.assertEqual(listed[0]["dmg"], {"name": "PR-Watch-v1.2.0.dmg",
                                            "url": "file:///releases/PR-Watch-v1.2.0.dmg"})

    def test_a_release_without_its_dmg_and_sha_is_no_update_yet(self):
        bare = dict(release("v1.4.0"), assets=[{"name": "PR-Watch-v1.4.0.dmg", "browser_download_url": "file:///x"}])
        with mock.patch.object(releases, "listed", return_value=[bare] + LISTED):
            self.assertEqual(appreleases.app_releases()[0]["version"], "v1.2.0", "its .sha256 not attached yet")

    def test_off_the_beta_is_no_update_and_on_it_is(self):
        info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.1.0", 0, ["v1.2.0"]))
        self.assertEqual([entry["version"] for entry in info["releases"]], ["v1.2.0", "v1.1.0", "v1.0.0"],
                         "kept whole: turning it on needs no new look")
        info = self.look(update_beta=True)
        self.assertEqual((info["newVersion"], info["behind"]), ("v1.2.0", 1))
        self.assertEqual([entry["version"] for entry in info["changes"]], ["v1.2.0"])

    def test_turned_on_it_offers_the_beta_the_last_look_found(self):
        state.remember(self.kit, self.config, **self.look())          # the look ran with Beta updates off
        info = appreleases.app_state(self.kit, dict(self.config, update_beta=True))
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.2.0", 1, ["v1.2.0"]))

    def test_only_betas_on_the_list_is_no_missing_release(self):
        with mock.patch.object(releases, "listed", return_value=[release("v1.2.0", prerelease=True)]):
            info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betasOnly"]), (None, 0, True))
        self.assertFalse(self.look()["betasOnly"], "a full release there")

    def test_a_beta_promoted_after_it_was_installed_is_nothing_new(self):
        self.running("v1.2.0")
        with mock.patch.object(releases, "listed", return_value=[release("v1.2.0"), release("v1.1.0")]):
            info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.2.0", 0, []))

    def test_on_a_beta_with_it_turned_off_nothing_goes_back_to_an_older_release(self):
        self.running("v1.2.0")
        info = self.look()
        self.assertEqual((info["newVersion"], info["behind"]), ("v1.1.0", 0))
        with mock.patch.object(releases, "listed", return_value=[release("v1.4.0")] + LISTED):
            self.assertEqual((self.look()["newVersion"], self.look()["behind"]), ("v1.4.0", 1),
                             "the next full release is an update")

    def test_an_app_that_does_not_say_where_its_releases_are_says_so(self):
        with mock.patch.object(appreleases, "app_upstream", return_value=None):
            with self.assertRaisesRegex(RuntimeError, "no UPSTREAM file"):
                appreleases.app_releases()
            self.assertEqual(appreleases.app_state(self.kit, self.config, [])["error"], appreleases.NO_UPSTREAM)


class Place(unittest.TestCase):
    """bin/release.sh and bin/build-app.sh write a remote's host/owner/repo into the app as its UPSTREAM."""

    def test_each_kind_of_remote_address_and_none_for_a_folder(self):
        for url in ("git@github.com:acme/pr-watch.git", "https://github.com/acme/pr-watch.git",
                    "ssh://git@github.com:22/acme/pr-watch.git", "https://github.com/acme/pr-watch"):
            with self.subTest(url=url):
                self.assertEqual(appreleases.place(url), ("github.com", "acme/pr-watch"))
        self.assertEqual([appreleases.place(url) for url in ("/Users/me/pr-watch", "", "https://github.com/acme")],
                         [None, None, None])


if __name__ == "__main__":
    unittest.main()
