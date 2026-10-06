"""Beta updates (bin/ghreleases.py, config update_beta): a release GitHub marks as a pre-release is a beta, which an
update takes only with Beta updates on (off by default). Plain functions, no sandbox: the release list given, and
bin/update.py's look of the desktop app on it with the app's files patched. A checkout's look through a sandbox:
test_update.QuickLook; bin/release.sh --prerelease and --promote: test_update.Release."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import ghreleases  # noqa: E402
import update  # noqa: E402


def release(tag, prerelease=False, draft=False):
    """One entry of GitHub's release list, with its DMG and the DMG's .sha256 attached."""
    dmg = f"PR-Watch-{tag}.dmg"
    return {"tag_name": tag, "prerelease": prerelease, "draft": draft, "body": f"### A change in {tag}\n- **Added** It.\n",
            "published_at": "2030-01-02T10:00:00Z", "html_url": f"https://github.com/acme/pr-watch/releases/tag/{tag}",
            "assets": [{"name": name, "browser_download_url": f"file:///releases/{name}"} for name in (dmg, dmg + ".sha256")]}


LISTED = [release("v1.3.0", draft=True), release("v1.2.0", prerelease=True), release("v1.1.0"), release("v1.0.0")]


class Marks(unittest.TestCase):
    """Which releases are betas, and which an update may take."""

    def test_a_published_pre_release_is_a_beta_and_a_draft_is_neither_beta_nor_full(self):
        self.assertEqual(ghreleases.marks(LISTED), {"betas": ["v1.2.0"], "fullReleases": ["v1.1.0", "v1.0.0"]})
        self.assertEqual(ghreleases.marks([release("v1.3.0", prerelease=True, draft=True)]),
                         {"betas": [], "fullReleases": []}, "a draft is not released yet")
        self.assertEqual((ghreleases.marks([]), ghreleases.marks(None)), ({"betas": [], "fullReleases": None},) * 2,
                         "no release at all (a fork with tags only): every tag counts")

    def test_off_an_update_takes_only_full_releases_and_on_the_betas_too(self):
        betas = ["v1.2.0"]
        self.assertFalse(ghreleases.wanted("v1.2.0", {}, betas), "off by default")
        self.assertFalse(ghreleases.wanted("v1.2.0", {"update_beta": False}, betas))
        self.assertTrue(ghreleases.wanted("v1.1.0", {}, betas), "a full release")
        self.assertTrue(ghreleases.wanted("v1.2.0", {"update_beta": True}, betas))
        self.assertTrue(ghreleases.wanted("v1.2.0", {}), "no marks known: a full release")

    def test_a_checkout_off_takes_only_a_tag_the_list_shows_as_a_full_release(self):
        betas, full = ["v1.2.0"], ["v1.1.0", "v1.0.0"]
        self.assertTrue(ghreleases.wanted("v1.1.0", {}, betas, full))
        self.assertFalse(ghreleases.wanted("v1.3.0", {}, betas, full), "a draft, or its release not made yet")
        self.assertFalse(ghreleases.wanted("v1.2.0", {}, betas, full))
        self.assertTrue(ghreleases.wanted("v1.3.0", {"update_beta": True}, betas, full), "on: every tag")

    def test_only_betas_on_the_page_adds_githubs_latest_and_a_full_release_there_does_not(self):
        latest = release("v1.0.0")
        asked = []

        def gh(host, *args, **kwargs):
            asked.append(args[1])
            return latest if args[1].endswith("/releases/latest") else [release("v1.2.0", prerelease=True)]
        with mock.patch.object(ghreleases.prwatch, "gh", side_effect=gh):
            self.assertEqual([entry["tag_name"] for entry in ghreleases.listed("github.com", "acme/pr-watch")],
                             ["v1.2.0", "v1.0.0"])
            self.assertEqual(asked, ["repos/acme/pr-watch/releases?per_page=30", "repos/acme/pr-watch/releases/latest"])
            latest = None                                   # no full release yet (an empty answer)
            self.assertEqual(len(ghreleases.listed("github.com", "acme/pr-watch")), 1)
        with mock.patch.object(ghreleases.prwatch, "gh", return_value=LISTED) as gh_called:
            self.assertEqual(ghreleases.listed("github.com", "acme/pr-watch"), LISTED)
        self.assertEqual(gh_called.call_count, 1, "a full release on the page: no second read")

    def test_a_checkout_reads_the_marks_of_a_github_remote_and_keeps_the_last_ones_when_it_cannot(self):
        with mock.patch.object(ghreleases, "listed", return_value=LISTED) as listed:
            self.assertEqual(ghreleases.tag_marks(("github.com", "acme/pr-watch"))["betas"], ["v1.2.0"])
            self.assertIsNone(ghreleases.tag_marks(None), "a remote that is no GitHub repo: none known")
        listed.assert_called_once_with("github.com", "acme/pr-watch")
        with mock.patch.object(ghreleases, "listed", side_effect=RuntimeError("could not read the releases")):
            self.assertIsNone(ghreleases.tag_marks(("github.com", "acme/pr-watch")), "None: the last look's stay")


class AppLook(unittest.TestCase):
    """bin/update.py's look of the desktop app, at v1.1.0 unless a test says else, on LISTED: a draft v1.3.0, a beta
    v1.2.0, then v1.1.0 and v1.0.0."""

    def setUp(self):
        self.config = {"state_dir": tempfile.mkdtemp()}
        self.addCleanup(shutil.rmtree, self.config["state_dir"], True)
        self.running("v1.1.0")
        for patch in (mock.patch.object(update, "app_upstream", return_value=("github.com", "acme/pr-watch")),
                      mock.patch.object(update, "read_file", return_value=""),          # the app's CHANGELOG.md
                      mock.patch.object(ghreleases, "listed", return_value=LISTED)):
            patch.start()
            self.addCleanup(patch.stop)

    def running(self, version):
        patch = mock.patch.object(update, "app_version", return_value=version)
        patch.start()
        self.addCleanup(patch.stop)

    def look(self, **config):
        return update.app_state(dict(self.config, **config), update.app_releases())

    def test_the_beta_is_listed_and_marked_the_draft_is_not(self):
        listed = update.app_releases()
        self.assertEqual([(entry["version"], entry["beta"]) for entry in listed],
                         [("v1.2.0", True), ("v1.1.0", False), ("v1.0.0", False)])

    def test_off_the_beta_is_no_update_and_on_it_is(self):
        info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.1.0", 0, ["v1.2.0"]))
        self.assertEqual([entry["version"] for entry in info["releases"]], ["v1.2.0", "v1.1.0", "v1.0.0"],
                         "kept whole: turning it on needs no new look")
        info = self.look(update_beta=True)
        self.assertEqual((info["newVersion"], info["behind"]), ("v1.2.0", 1))
        self.assertEqual([entry["version"] for entry in info["changes"]], ["v1.2.0"])

    def test_turned_on_it_offers_the_beta_the_last_look_found(self):
        update.remember(self.config, **self.look())          # the look ran with Beta updates off
        info = update.app_state(dict(self.config, update_beta=True))
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.2.0", 1, ["v1.2.0"]))

    def test_only_betas_on_the_list_is_no_missing_release(self):
        with mock.patch.object(ghreleases, "listed", return_value=[release("v1.2.0", prerelease=True)]):
            info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betasOnly"]), (None, 0, True))
        self.assertFalse(self.look()["betasOnly"], "a full release there")

    def test_a_beta_promoted_after_it_was_installed_is_nothing_new(self):
        self.running("v1.2.0")
        with mock.patch.object(ghreleases, "listed", return_value=[release("v1.2.0"), release("v1.1.0")]):
            info = self.look()
        self.assertEqual((info["newVersion"], info["behind"], info["betas"]), ("v1.2.0", 0, []))

    def test_on_a_beta_with_it_turned_off_nothing_goes_back_to_an_older_release(self):
        self.running("v1.2.0")
        info = self.look()
        self.assertEqual((info["newVersion"], info["behind"]), ("v1.1.0", 0))
        with mock.patch.object(ghreleases, "listed", return_value=[release("v1.4.0")] + LISTED):
            self.assertEqual((self.look()["newVersion"], self.look()["behind"]), ("v1.4.0", 1),
                             "the next full release is an update")


if __name__ == "__main__":
    unittest.main()
