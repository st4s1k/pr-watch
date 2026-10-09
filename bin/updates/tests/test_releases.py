"""Beta updates (releases.py, config update_beta): a release GitHub marks as a pre-release is a beta, which an
update takes only with Beta updates on (off by default). Plain functions, no sandbox: the release list given. The
desktop app's look on it: test_appreleases.py; a checkout's look through a sandbox: tests/test_update.py QuickLook;
bin/release.sh --prerelease and --promote: tests/test_update.py Release. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import releases  # noqa: E402
from updates.tests.fixtures import LISTED, release  # noqa: E402


class Marks(unittest.TestCase):
    """Which releases are betas, and which an update may take."""

    def test_a_published_pre_release_is_a_beta_and_a_draft_is_neither_beta_nor_full(self):
        self.assertEqual(releases.marks(LISTED), {"betas": ["v1.2.0"], "fullReleases": ["v1.1.0", "v1.0.0"]})
        self.assertEqual(releases.marks([release("v1.3.0", prerelease=True, draft=True)]),
                         {"betas": [], "fullReleases": []}, "a draft is not released yet")
        self.assertEqual((releases.marks([]), releases.marks(None)), ({"betas": [], "fullReleases": None},) * 2,
                         "no release at all (a fork with tags only): every tag counts")

    def test_off_an_update_takes_only_full_releases_and_on_the_betas_too(self):
        betas = ["v1.2.0"]
        self.assertFalse(releases.wanted("v1.2.0", {}, betas), "off by default")
        self.assertFalse(releases.wanted("v1.2.0", {"update_beta": False}, betas))
        self.assertTrue(releases.wanted("v1.1.0", {}, betas), "a full release")
        self.assertTrue(releases.wanted("v1.2.0", {"update_beta": True}, betas))
        self.assertTrue(releases.wanted("v1.2.0", {}), "no marks known: a full release")

    def test_a_checkout_off_takes_only_a_tag_the_list_shows_as_a_full_release(self):
        betas, full = ["v1.2.0"], ["v1.1.0", "v1.0.0"]
        self.assertTrue(releases.wanted("v1.1.0", {}, betas, full))
        self.assertFalse(releases.wanted("v1.3.0", {}, betas, full), "a draft, or its release not made yet")
        self.assertFalse(releases.wanted("v1.2.0", {}, betas, full))
        self.assertTrue(releases.wanted("v1.3.0", {"update_beta": True}, betas, full), "on: every tag")

    def test_only_betas_on_the_page_adds_githubs_latest_and_a_full_release_there_does_not(self):
        latest = release("v1.0.0")
        asked = []

        def gh(host, *args, **kwargs):
            asked.append(args[1])
            return latest if args[1].endswith("/releases/latest") else [release("v1.2.0", prerelease=True)]
        with mock.patch.object(releases.github, "gh", side_effect=gh):
            self.assertEqual([entry["tag_name"] for entry in releases.listed("github.com", "acme/pr-watch")],
                             ["v1.2.0", "v1.0.0"])
            self.assertEqual(asked, ["repos/acme/pr-watch/releases?per_page=30", "repos/acme/pr-watch/releases/latest"])
            latest = None                                   # no full release yet (an empty answer)
            self.assertEqual(len(releases.listed("github.com", "acme/pr-watch")), 1)
        with mock.patch.object(releases.github, "gh", return_value=LISTED) as gh_called:
            self.assertEqual(releases.listed("github.com", "acme/pr-watch"), LISTED)
        self.assertEqual(gh_called.call_count, 1, "a full release on the page: no second read")

    def test_a_checkout_reads_the_marks_of_a_github_remote_and_keeps_the_last_ones_when_it_cannot(self):
        with mock.patch.object(releases, "listed", return_value=LISTED) as listed:
            self.assertEqual(releases.tag_marks(("github.com", "acme/pr-watch"))["betas"], ["v1.2.0"])
            self.assertIsNone(releases.tag_marks(None), "a remote that is no GitHub repo: none known")
        listed.assert_called_once_with("github.com", "acme/pr-watch")
        with mock.patch.object(releases, "listed", side_effect=RuntimeError("could not read the releases")):
            self.assertIsNone(releases.tag_marks(("github.com", "acme/pr-watch")), "None: the last look's stay")

    def test_an_enterprise_host_gh_cannot_read_says_to_log_in(self):
        with mock.patch.object(releases.github, "gh", side_effect=RuntimeError("gh api: HTTP 401: Bad credentials")):
            with self.assertRaisesRegex(RuntimeError, "gh is not logged in to git.acme.com"):
                releases.listed("git.acme.com", "acme/pr-watch")


class QuickLook(unittest.TestCase):
    """The quick look's one conditional request: gh -i's head (core/github.py head), its status and ETag."""

    def answered(self, stdout):
        return mock.patch.object(releases.github, "started", return_value=mock.Mock(stdout=stdout, returncode=1))

    def test_a_304_is_unchanged_and_keeps_the_etag_it_asked_with(self):
        with self.answered('HTTP/2.0 304 Not Modified\r\nEtag: "abc"\r\n\r\n') as started:
            self.assertEqual(releases.ask("github.com", "acme/pr-watch", '"abc"'), (304, '"abc"'))
        args = started.call_args[0][1]
        self.assertEqual(args[:3], ["api", "-i", "repos/acme/pr-watch/releases?per_page=30"])
        self.assertEqual(args[3:], ["-H", 'If-None-Match: "abc"'])

    def test_a_200_gives_its_new_etag_and_no_answer_on_an_enterprise_host_gives_none(self):
        with self.answered('HTTP/2.0 200 OK\r\nETag: "new"\r\n\r\n[]'):
            self.assertEqual(releases.ask("github.com", "acme/pr-watch", '"old"'), (200, '"new"'))
        with self.answered(""):
            self.assertEqual(releases.ask("git.acme.com", "acme/pr-watch", None), (None, None))


if __name__ == "__main__":
    unittest.main()
